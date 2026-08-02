trait Named {
    fn name(&self) -> &str;
}

struct Service;

impl Named for Service {
    fn name(&self) -> &str {
        "symbotree"
    }
}
