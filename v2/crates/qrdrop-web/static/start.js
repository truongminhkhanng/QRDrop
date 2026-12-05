import init from "./qrdrop_web.js";

try {
  await init();
} catch {
  document.querySelector("#status").textContent = "Không thể mở QRDrop. Hãy tải lại trang.";
}
