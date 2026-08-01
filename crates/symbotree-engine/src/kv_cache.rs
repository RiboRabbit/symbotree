//! PagedAttention-style KV-cache memory management (ENGINE-401).
//!
//! Sequence footprints are broken into fixed-size pages so continuous
//! autonomous editing loops stay inside the 16–24 GiB VRAM envelope. Pages
//! that fall outside the current attention focus are evicted (LRU) before a
//! new reservation is attempted.

use crate::vram::{VramBudget, VramOom, VramSnapshot};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use thiserror::Error;

/// Default page size for symbolic attention KV blocks (~256 KiB).
pub const DEFAULT_PAGE_BYTES: u64 = 256 * 1024;
/// Default maximum resident pages (~8 GiB / 256 KiB ≈ 32768, but we keep a
/// smaller working set so soft-target pressure triggers eviction early).
pub const DEFAULT_MAX_RESIDENT_PAGES: usize = 4096;

/// One KV page keyed by a structural focus token (typically a [`NodeHash`]
/// digest or a compact attention slot id).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KvPage {
    pub page_id: u64,
    pub focus_key: String,
    pub bytes: u64,
    /// Compact token count represented by this page (never raw source lines).
    pub token_slots: u32,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum KvCacheError {
    #[error(transparent)]
    Vram(#[from] VramOom),
    #[error("kv-cache page `{0}` not found")]
    MissingPage(u64),
}

/// Paged KV cache with LRU eviction tied to a [`VramBudget`].
#[derive(Debug, Clone)]
pub struct PagedKvCache {
    page_bytes: u64,
    max_resident: usize,
    next_page_id: u64,
    pages: HashMap<u64, KvPage>,
    /// Focus key → resident page ids (one focus may span multiple pages).
    by_focus: HashMap<String, Vec<u64>>,
    lru: VecDeque<u64>,
    budget: VramBudget,
    evictions: u64,
}

impl Default for PagedKvCache {
    fn default() -> Self {
        Self::new(
            DEFAULT_PAGE_BYTES,
            DEFAULT_MAX_RESIDENT_PAGES,
            VramBudget::default(),
        )
    }
}

impl PagedKvCache {
    pub fn new(page_bytes: u64, max_resident: usize, budget: VramBudget) -> Self {
        Self {
            page_bytes: page_bytes.max(1),
            max_resident: max_resident.max(1),
            next_page_id: 1,
            pages: HashMap::new(),
            by_focus: HashMap::new(),
            lru: VecDeque::new(),
            budget,
            evictions: 0,
        }
    }

    pub fn budget(&self) -> &VramBudget {
        &self.budget
    }

    pub fn budget_mut(&mut self) -> &mut VramBudget {
        &mut self.budget
    }

    pub fn resident_pages(&self) -> usize {
        self.pages.len()
    }

    pub fn evictions(&self) -> u64 {
        self.evictions
    }

    pub fn snapshot(&self) -> VramSnapshot {
        self.budget.snapshot()
    }

    /// Ensure `token_slots` for `focus_key` are resident. Allocates pages as
    /// needed and evicts LRU pages when over the soft target or max residency.
    pub fn pin_focus(
        &mut self,
        focus_key: &str,
        token_slots: u32,
    ) -> Result<Vec<u64>, KvCacheError> {
        if let Some(existing) = self.by_focus.get(focus_key).cloned() {
            for id in &existing {
                self.touch(*id);
            }
            return Ok(existing);
        }

        let pages_needed = (token_slots as u64).max(1).div_ceil(self.page_bytes).max(1) as usize;
        self.ensure_capacity(pages_needed)?;

        let mut allocated = Vec::with_capacity(pages_needed);
        for _ in 0..pages_needed {
            self.evict_until_fits(self.page_bytes)?;
            self.budget.reserve(self.page_bytes)?;
            let page_id = self.next_page_id;
            self.next_page_id = self.next_page_id.saturating_add(1);
            let page = KvPage {
                page_id,
                focus_key: focus_key.to_string(),
                bytes: self.page_bytes,
                token_slots: token_slots.min(u32::try_from(self.page_bytes).unwrap_or(u32::MAX)),
            };
            self.pages.insert(page_id, page);
            self.lru.push_back(page_id);
            allocated.push(page_id);
        }
        self.by_focus
            .insert(focus_key.to_string(), allocated.clone());
        Ok(allocated)
    }

    /// Drop all pages for a focus key (e.g. after a surgery target is retired).
    pub fn drop_focus(&mut self, focus_key: &str) {
        if let Some(ids) = self.by_focus.remove(focus_key) {
            for id in ids {
                self.evict_page(id);
            }
        }
    }

    fn ensure_capacity(&mut self, additional: usize) -> Result<(), KvCacheError> {
        while self.pages.len() + additional > self.max_resident {
            if !self.evict_lru() {
                break;
            }
        }
        Ok(())
    }

    fn evict_until_fits(&mut self, need: u64) -> Result<(), KvCacheError> {
        while self.budget.used_bytes().saturating_add(need) > self.budget.ceiling_bytes()
            || (self.budget.over_soft_target() && !self.lru.is_empty())
        {
            if !self.evict_lru() {
                break;
            }
            if self.budget.used_bytes().saturating_add(need) <= self.budget.ceiling_bytes()
                && !self.budget.over_soft_target()
            {
                break;
            }
        }
        Ok(())
    }

    fn evict_lru(&mut self) -> bool {
        let Some(id) = self.lru.pop_front() else {
            return false;
        };
        self.evict_page(id);
        true
    }

    fn evict_page(&mut self, page_id: u64) {
        if let Some(page) = self.pages.remove(&page_id) {
            self.budget.release(page.bytes);
            self.evictions = self.evictions.saturating_add(1);
            if let Some(ids) = self.by_focus.get_mut(&page.focus_key) {
                ids.retain(|id| *id != page_id);
                if ids.is_empty() {
                    self.by_focus.remove(&page.focus_key);
                }
            }
            self.lru.retain(|id| *id != page_id);
        }
    }

    fn touch(&mut self, page_id: u64) {
        if self.pages.contains_key(&page_id) {
            self.lru.retain(|id| *id != page_id);
            self.lru.push_back(page_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vram::VramBudget;

    #[test]
    fn pins_and_evicts_under_tight_budget() {
        // Tiny budget forces eviction on every new focus.
        let budget = VramBudget::with_ceiling(3 * 1024);
        let mut cache = PagedKvCache::new(1024, 2, budget);
        cache.pin_focus("a", 8).unwrap();
        cache.pin_focus("b", 8).unwrap();
        assert_eq!(cache.resident_pages(), 2);
        cache.pin_focus("c", 8).unwrap();
        assert!(cache.resident_pages() <= 2);
        assert!(cache.evictions() >= 1);
        assert!(cache.budget().within_hard_ceiling());
    }
}
