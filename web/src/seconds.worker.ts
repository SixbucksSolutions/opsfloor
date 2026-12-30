// Says each second that one has passed: see `seconds.ts`.
setInterval(() => {
  postMessage("second");
}, 1000);
