// The button next to the install command.
const button = document.getElementById("copy");
const command = document.getElementById("cmd");
const { copied, failed } = button.dataset;
const label = button.textContent;

button.addEventListener("click", async () => {
  try {
    await navigator.clipboard.writeText(command.textContent);
    button.textContent = copied;
  } catch {
    getSelection().selectAllChildren(command);
    button.textContent = failed;
  }
  setTimeout(() => { button.textContent = label; }, 2000);
});
