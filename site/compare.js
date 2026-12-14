// abap-cleaner.html: the example picker of a phone. Under 640px the list of
// examples is hidden and a <select> stands above the open example; choosing
// an example there chooses its tab (assets/system.js shows its panel), and a
// tab chosen in the list, by pointer or arrow key, moves the select along.
const pick = document.getElementById("ex-pick");
const list = document.querySelector('#examples [role="tablist"]');
if (pick && list) {
  pick.addEventListener("change", () => document.getElementById(pick.value)?.click());
  new MutationObserver(() => {
    const on = list.querySelector('[role="tab"][aria-selected="true"]');
    if (on && pick.value !== on.id) pick.value = on.id;
  }).observe(list, { subtree: true, attributeFilter: ["aria-selected"] });
}
