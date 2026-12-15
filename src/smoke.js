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
    if (!state.private) {
      await run("restore");
      if (state.restore || $("#restore").textContent !== "Выкл") throw Error("restore settings");
    }
    await run("idle");
    if (!state.idle || $("#idle").textContent !== "Вкл") throw Error("idle mode");
    await run("idle");
    await run("theme");
    if (!state.light) throw Error("theme");
    await run("menu:tasks");
    if (!state.tasks.length) throw Error("tasks");
    await run("menu");
    await run("record");
    const input = $("#url");
    input.focus();
    input.value = "example.com";
    input.form.requestSubmit();
    await wait(400);
    for (let i = 0; i < 60 && !state.tabs[0].title.includes("Example Domain"); i++) await wait(200);
    if (!state.tabs[0].title.includes("Example Domain")) throw Error("page");
    await run("focus");
    input.value = "unfinished";
    input.blur();
    await wait(100);
    if (input.value !== "https://example.com/")
      throw Error(
        "address mismatch " +
          JSON.stringify([input.value, state.tabs[0].url, document.hasFocus(), document.activeElement.id]),
      );
    await run("panel");
    await run("keep");
    await run("park");
    if (!state.live[0]) throw Error("park pin");
    await run("keep");
    $("#park").click();
    await wait(800);
    if (state.live[0] || $("#parked").hidden) throw Error("park");
    $("#parked button").click();
    await wait(900);
    if (!state.live[0] || !$("#parked").hidden) throw Error("unpark");
    await run("panel");
    await run("group:2");
    await run("bookmark");
    await run("keep");
    await run("new");
    await run("sweep");
    await wait(500);
    if (!state.live[0]) throw Error("keep");
    await run("tab:0");
    await run("keep");
    await run("tab:1");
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
    await run("menu");
    await run("close:0");
    if (state.active !== 0 || !state.live[0]) throw Error("background close");
    await run("close");
    await run("undo");
    if (state.tabs[state.active].group !== 2) throw Error("undo");
    send("smoke:ok " + (state.private ? "private" : "normal"));
  } catch (e) {
    window.ipc.postMessage("smoke:" + String(e));
  }
})();
