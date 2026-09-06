(function (global) {
  const CURRENT_KEY = "story-canvas.current";

  class ApiError extends Error {
    constructor(message, status, payload) {
      super(message);
      this.name = "ApiError";
      this.status = status;
      this.payload = payload || {};
    }
  }

  async function request(path, options) {
    const response = await fetch(path, options);
    const data = await response.json().catch(() => ({}));
    if (!response.ok || data.ok === false) {
      throw new ApiError(data.error || `HTTP ${response.status}`, response.status, data);
    }
    return data;
  }

  const API = {
    available: false,
    features: [],
    currentKey: CURRENT_KEY,
    ApiError,

    async probe() {
      try {
        const health = await request("/api/health");
        API.available = Boolean(health.ok);
        API.features = health.features || [];
        return health;
      } catch (err) {
        API.available = false;
        API.features = [];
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

    copy(id, title) {
      return request("/api/stories/" + encodeURIComponent(id) + "/copy", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(title ? { title } : {}),
      }).then((data) => data.story);
    },

    importStory(story, replace) {
      return request("/api/stories/import", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ story, replace: Boolean(replace) }),
      }).then((data) => data.story);
    },

    media(id) {
      return request("/api/stories/" + encodeURIComponent(id) + "/media").then((data) => data.media || []);
    },

    removeMedia(id, name) {
      return request(
        "/api/stories/" + encodeURIComponent(id) + "/media/" + encodeURIComponent(name),
        { method: "DELETE" }
      );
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
