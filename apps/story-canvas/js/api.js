(function (global) {
  const CURRENT_KEY = "story-canvas.current";

  async function request(path, options) {
    const response = await fetch(path, options);
    const data = await response.json().catch(() => ({}));
    if (!response.ok || data.ok === false) {
      throw new Error(data.error || `HTTP ${response.status}`);
    }
    return data;
  }

  const API = {
    available: false,
    currentKey: CURRENT_KEY,

    async probe() {
      try {
        const health = await request("/api/health");
        API.available = Boolean(health.ok);
        return health;
      } catch (err) {
        API.available = false;
        return null;
      }
    },

    list() {
      return request("/api/stories").then((data) => data.stories || []);
    },

    get(id) {
      return request("/api/stories/" + encodeURIComponent(id)).then((data) => data.story);
    },

    create(story) {
      return request("/api/stories", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ story }),
      }).then((data) => data.story);
    },

    put(story) {
      return request("/api/stories/" + encodeURIComponent(story.id), {
        method: "PUT",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ story }),
      }).then((data) => data.story);
    },

    remove(id) {
      return request("/api/stories/" + encodeURIComponent(id), { method: "DELETE" });
    },

    async upload(storyId, file) {
      const body = new FormData();
      body.append("file", file, file.name || "frame");
      const data = await request("/api/stories/" + encodeURIComponent(storyId) + "/media", {
        method: "POST",
        body,
      });
      return data.src;
    },

    remember(id) {
      if (id) localStorage.setItem(CURRENT_KEY, id);
    },

    remembered() {
      return localStorage.getItem(CURRENT_KEY) || "";
    },
  };

  global.StoryAPI = API;
})(window);
