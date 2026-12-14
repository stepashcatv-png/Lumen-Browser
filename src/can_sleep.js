// Fail closed if access to page state is unavailable.
(() => {
  if (window.__lumenEdited || document.readyState !== "complete") return false;
  if (document.activeElement?.isContentEditable || document.pictureInPictureElement) return false;
  for (const media of document.querySelectorAll("audio,video")) {
    if (!media.paused && !media.ended) return false;
  }
  for (const field of document.querySelectorAll("textarea,input,option")) {
    if (field.type === "hidden") continue;
    if (field.type === "checkbox" || field.type === "radio") {
      if (field.checked !== field.defaultChecked) return false;
    } else if (field.tagName === "OPTION") {
      const parent = field.closest("select");
      if (
        field.selected !== field.defaultSelected &&
        (parent?.multiple || parent?.selectedIndex !== 0 || parent.querySelector("[selected]"))
      )
        return false;
    } else if (field.value !== field.defaultValue) return false;
  }
  return true;
})();
