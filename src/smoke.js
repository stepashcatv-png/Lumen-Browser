(async () => {
  const wait = (ms) => new Promise((r) => setTimeout(r, ms)),
    run = async (s) => {
      send(s);
      await wait(300);
    };
  try {
    if (!state) throw Error("ready");
    await run("menu:settings");
    if ($("#desk").hidden || $("#settings").hidden) throw Error("menu");
    await run("theme");
    if (!state.light) throw Error("theme");
    await run("menu:tasks");
    if (!state.tasks.length) throw Error("tasks");
    await run("menu");
    await run("record");
    await run("go:https://example.com/");
    for (let i = 0; i < 60 && !state.tabs[0].title.includes("Example Domain"); i++) await wait(200);
    if (!state.tabs[0].title.includes("Example Domain")) throw Error("page");
    await run("group:2");
    await run("bookmark");
    await run("new");
    await run("move:0,1");
    if (state.tabs[1].group !== 2 || state.marks.length !== 1 || state.active !== 0) throw Error("move");
    await run("sweep");
    await wait(800);
    if (state.live[1]) throw Error("sweep");
    await run("tab:1");
    await wait(650);
    if (!state.live[1]) throw Error("restore");
    await run("menu:history");
    if (state.history.length !== (state.private ? 0 : 1)) throw Error("history");
    send("smoke:ok " + (state.private ? "private" : "normal"));
  } catch (e) {
    window.ipc.postMessage("smoke:" + String(e));
  }
})();
