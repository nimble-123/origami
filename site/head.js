// Runs in <head>, before the first paint, as a file because the page's
// Content-Security-Policy allows no inline script. The hero's words wait for
// the motion layer (assets/motion/motion.js) instead of flashing, and the
// scroll moments (assets/moments) get their guard; each class has a safety
// mark, so a late or failed script never keeps anything hidden.
document.documentElement.classList.add("m-enter", "mo-js");
setTimeout(() => document.documentElement.classList.add("m-enter-done"), 700);
setTimeout(() => document.documentElement.classList.add("mo-safe"), 2500);
