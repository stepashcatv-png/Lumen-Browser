(async () => {
  const wait = (ms) => new Promise((r) => setTimeout(r, ms)),
    results = [];
  const sites = [
    "www.youtube.com/watch?v=jNQXAC9IVRw",
    "example.com",
    "ru.wikipedia.org/wiki/Rust",
    "github.com/rust-lang/rust",
    "www.rust-lang.org/",
    "www.google.com/",
    "ya.ru/",
    "developer.mozilla.org/ru/",
    "www.openstreetmap.org/",
    "www.reddit.com/r/rust/",
    "www.youtube.com/",
  ];
  try {
    let seq = 0;
    for (const [index, site] of sites.entries()) {
      if (index) {
        send("new");
        for (let i = 0; i < 30 && state.tabs[state.active].url; i++) await wait(100);
      }
      const target = site.split("/")[0].replace(/^www\./, ""),
        watch = site.includes("watch?");
      send("go:https://" + site);
      const playback = [];
      let result = { error: "timeout" };
      for (let n = 0; n < (watch ? 32 : 10); n++) {
        await wait(900);
        send("sample:" + ++seq);
        for (let j = 0; j < 12 && window.sample?.seq !== seq; j++) await wait(100);
        if (window.sample?.seq !== seq) continue;
        const data = window.sample.value;
        if (!data?.host || data.host.replace(/^www\./, "") !== target) continue;
        result = data;
        if (watch && data.video) playback.push(data.video);
        if (watch && data.video?.ended) break;
        if (!watch && n >= 2 && data.ready === "complete" && (data.visible > 100 || data.error)) break;
      }
      results.push({ site, playback, ...result });
      if (watch) send("close");
    }
  } catch (e) {
    results.push({ error: String(e) });
  }
  send("smoke:" + JSON.stringify(results));
})();
