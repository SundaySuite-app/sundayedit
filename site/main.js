// The question card on the front page. The page reads fine without it.
(() => {
  const words = [...document.querySelectorAll("[data-word]")];
  const card = document.getElementById("card");
  const after = document.getElementById("after");
  const answers = [...card.querySelectorAll("button")];

  const show = (text, done) => {
    for (const w of words) {
      w.textContent = text;
      w.classList.toggle("ok", done);
    }
  };

  const answer = (button) => {
    const word = button.dataset.answer;
    show(word || "Bergan", Boolean(word));
    card.hidden = true;
    after.textContent = word
      ? `✓ “${word}” in 2 places. `
      : "Skipped. It stays yellow until you decide. ";
    const again = document.createElement("button");
    again.type = "button";
    again.textContent = "Undo";
    again.onclick = () => {
      show("Bergan", false);
      after.textContent = "";
      card.hidden = false;
      answers[0].focus();
    };
    after.append(again);
    again.focus();
  };

  for (const b of answers) b.onclick = () => answer(b);
  addEventListener("keydown", (e) => {
    if (card.hidden || e.metaKey || e.ctrlKey || e.altKey) return;
    answers[Number(e.key) - 1]?.click();
  });
})();
