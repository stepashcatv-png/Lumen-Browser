(async () => {
  const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
  const results = [];
  let seq = 0;
  send("delay:0");
  for (const site of [
    "example.com",
    "rust-lang.org",
    "ru.wikipedia.org/wiki/Rust",
    "github.com/rust-lang/rust",
    "www.google.com",
  ]) {
    if (results.length) {
      send("new");
      for (let j = 0; j < 40 && state.active !== results.length; j++) await wait(100);
    }
    send("go:https://" + site);
    let data;
    for (let i = 0; i < 15; i++) {
      await wait(1000);
      send("sample:" + ++seq);
      for (let j = 0; j < 10 && window.sample?.seq !== seq; j++) await wait(100);
      if (window.sample?.seq !== seq) continue;
      data = window.sample.value;
      if (
        data?.host?.replace(/^www\./, "") === site.split("/")[0].replace(/^www\./, "") &&
        data.ready === "complete" &&
        data.visible > 50 &&
        !state.busy[state.active]
      )
        break;
    }
    results.push({ site, data });
  }
  await wait(22000);
  send("delay:5");
  await wait(42000);
  send("smoke:" + JSON.stringify({ results, live: state.live, blocked: state.blocked }));
})();
