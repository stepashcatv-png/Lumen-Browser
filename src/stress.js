(async () => {
  const wait = (t) => new Promise((r) => setTimeout(r, t));
  async function until(f, label) {
    for (let i = 0; i < 100; i++) {
      if (f()) return;
      await wait(100);
    }
    throw Error(label);
  }
  const count = () => state.live.filter(Boolean).length;
  const loaded = (i) =>
    state.active === i &&
    state.tabs[i]?.title === "Page " + i &&
    !state.busy[i] &&
    state.live[i];
  try {
    send("delay:30");
    for (let i = 0; i < 30; i++) {
      if (i) {
        send("new");
        await until(() => state.active === i, "new " + i);
      }
      send("go:http://127.0.0.1:PORT/" + i);
      await until(() => loaded(i), "load " + i);
      if (!i) {
        send("keep");
        await until(() => state.tabs[0].keep, "keep");
      }
    }
    const before = count(),
      start = Date.now();
    for (let i = 0; i < 48 && count() > 3; i++) await wait(1000);
    const underPressure = count();
    for (let i = 0; i < 42 && count() > 2; i++) await wait(1000);
    const after = count(),
      elapsed = (Date.now() - start) / 1000;
    if (!state.live[0] || !loaded(29) || after !== 2)
      throw Error("timer " + after);
    await wait(6000);
    send("tab:1");
    await until(() => loaded(1), "restore");
    send(
      "smoke:" +
        JSON.stringify({
          tabs: state.tabs.length,
          before,
          underPressure,
          after,
          elapsed,
          restored: count(),
          kept: state.live[0],
        }),
    );
  } catch (e) {
    send("smoke:" + String(e));
  }
})();
