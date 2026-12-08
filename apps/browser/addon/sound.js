// mp-browser: tells the browser whether this frame plays sound (M&P Browser step 3), so a
// tab playing sound never sleeps; Chromium has no such signal for an embedding app.
// Read by cef/engine.c `console`. Media outside the page (`new Audio()`) and Web Audio
// alone are not seen.
(() => {
  const me = Math.random().toString(36).slice(2, 12);
  let was = false;
  const check = () => {
    const on = [...document.querySelectorAll('audio,video')].some((m) => !m.paused && !m.muted && m.volume > 0);
    if (on !== was) {
      was = on;
      console.log(`mp-sound ${me} ${on ? 1 : 0}`);
    }
  };
  // Media events don't bubble: caught on their way down.
  for (const e of ['playing', 'pause', 'ended', 'volumechange', 'emptied']) addEventListener(e, check, true);
})();
