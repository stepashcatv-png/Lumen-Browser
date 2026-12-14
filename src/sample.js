(() => {
  const text = document.body?.innerText || "";
  const video = document.querySelector("video");
  if (video && !video.ended && video.paused && video.readyState >= 2 && (window.__lumenPlayed || 0) < 3) {
    window.__lumenPlayed = (window.__lumenPlayed || 0) + 1;
    video.muted = true;
    video.play().catch((err) => {
      window.__lumenPlayError = err.name;
    });
  }
  return {
    host: location.hostname,
    visibility: document.visibilityState,
    playError: window.__lumenPlayError,
    title: document.title.slice(0, 90),
    visible: text.trim().length,
    links: [...document.links].filter((a) => a.getClientRects().length).length,
    images: [...document.images].filter((im) => im.naturalWidth > 0).length,
    ready: document.readyState,
    error: text.match(/(?:ERR_|DNS_PROBE_)[A-Z_]+/)?.[0],
    challenge: /just a moment|verify you are human|вы не робот|prove your humanity|captcha/i.test(
      document.title + " " + text.slice(0, 220),
    ),
    video: video
      ? {
          time: video.currentTime,
          width: video.videoWidth,
          paused: video.paused,
          ended: video.ended,
          ready: video.readyState,
          frames: video.getVideoPlaybackQuality()?.totalVideoFrames,
          duration: video.duration,
          error: video.error?.code,
        }
      : null,
  };
})();
