import init from "./qrdrop_web.js";
window.addEventListener("hashchange", () => window.location.reload());

try {
  await init();
} catch {
  document.querySelector("#status").textContent = "Không thể mở QRDrop. Hãy tải lại trang.";
}
