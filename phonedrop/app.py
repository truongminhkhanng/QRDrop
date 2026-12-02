"""PhoneDrop desktop UI and self-contained mobile page."""
from __future__ import annotations

import json
import os
from pathlib import Path
import queue
import sys
import threading

from core import PhoneDropServer, SESSION_SECONDS, State
from version import APP_VERSION
from viewmodel import change_executable_policy

MOBILE_HTML = r'''<!doctype html>
<html lang="vi"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="referrer" content="no-referrer"><title>PhoneDrop</title>
<style nonce="__NONCE__">
:root {
  color-scheme: dark;
  --canvas: #141719;
  --surface: #24292b;
  --text: #f3f6f5;
  --muted: #bcc8c5;
  --mint: #9de6cd;
  --line: #485250;
  --edge: #75847f;
  --focus: #ffe4a8;
  font: 100%/1.55 system-ui, sans-serif;
  background: var(--canvas);
  color: var(--text);
}
* { box-sizing: border-box; }
[hidden] { display: none !important; }
body {
  margin: 0;
  min-height: 100vh;
  padding: clamp(20px, 6vw, 64px) clamp(12px, 4vw, 32px) 40px;
  background: radial-gradient(ellipse at top right, #30413c, transparent 52rem), var(--canvas);
}
main { max-width: 36rem; margin: auto; overflow-wrap: anywhere; }
header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 8px;
  padding-bottom: 16px;
  border-bottom: 1px solid var(--line);
}
.brand { font-size: 1.35rem; font-weight: 750; letter-spacing: -.035em; }
.badge {
  padding: 4px 12px;
  border: 1px solid var(--edge);
  border-radius: 2rem;
  font-size: .875rem;
  background: var(--surface);
}
.steps, .muted, details, .file p { font-size: .9375rem; color: var(--muted); }
.steps { margin: 16px 0; }
.steps span, .ok { color: var(--mint); }
.panel {
  padding: clamp(18px, 5vw, 36px);
  margin-bottom: 20px;
  border: 1px solid var(--line);
  border-top-color: var(--edge);
  border-radius: 24px;
  background: var(--surface);
  box-shadow: inset 0 1px 0 #ffffff12, 0 12px 32px #0003;
}
h1 { margin: 0; font-size: clamp(1.55rem, 5vw, 2.15rem); line-height: 1.2; letter-spacing: -.035em; }
p { margin: 8px 0; }
#controls { margin-top: 24px; }
button {
  width: 100%;
  min-height: 48px;
  padding: 10px 16px;
  border: 1px solid var(--edge);
  border-radius: 12px;
  background: #343d3a;
  color: var(--text);
  font: inherit;
  font-weight: 650;
  cursor: pointer;
  transition: border-color 140ms ease-out;
}
button.primary { margin-top: 12px; background: var(--mint); color: #10271f; }
button:disabled { color: #b2bbb8; background: #343936; cursor: default; }
button:focus-visible, summary:focus-visible { outline: 3px solid var(--focus); outline-offset: 3px; }
@media (hover: hover) { button:enabled:hover, summary:hover { border-color: var(--mint); } }
.file { padding: 12px 0; border-top: 1px solid var(--line); }
.file:first-child, #summary { margin-top: 16px; }
#results > li { content-visibility: auto; contain-intrinsic-size: auto 96px; }
#queue { list-style: none; margin: 0; padding: 0; max-height: min(12rem, 30vh); overflow-y: auto; }
#queue li { display: flex; flex-wrap: wrap; align-items: baseline; justify-content: space-between;
  gap: 2px 12px; padding: 6px 0; border-bottom: 1px solid var(--line); }
#queue .filename { min-width: 0; overflow-wrap: anywhere; }
#queue span { font-size: .875rem; }
.filename, #summary { font-weight: 650; }
progress { width: 100%; height: 12px; accent-color: var(--mint); }
.result { white-space: pre-wrap; }
.error, .file .error { color: #ffb4ac; }
.file .ok { color: var(--mint); }
details { margin-top: 16px; }
summary { min-height: 44px; padding: 12px 0; border-top: 1px solid var(--line); cursor: pointer; }
@supports ((backdrop-filter: blur(1px)) or (-webkit-backdrop-filter: blur(1px))) {
  .panel {
    background: linear-gradient(135deg, #39443ee6, #222628ed 72%);
    -webkit-backdrop-filter: blur(14px);
    backdrop-filter: blur(14px);
  }
}
@media (prefers-reduced-transparency: reduce) {
  .panel { background: var(--surface); -webkit-backdrop-filter: none; backdrop-filter: none; }
}
@media (prefers-reduced-motion: reduce) { button { transition: none; } }
@media (forced-colors: active) {
  body, .panel, .badge { background: Canvas; color: CanvasText; }
  .panel { box-shadow: none; -webkit-backdrop-filter: none; backdrop-filter: none; }
  button:disabled { color: GrayText; }
  button:focus-visible, summary:focus-visible { outline-color: Highlight; }
}
</style></head><body><main>
<header><span class="brand">PhoneDrop</span><span class="badge" id="badge">Chờ xác nhận</span></header>
<p class="steps">1. Quét QR &nbsp; / &nbsp; 2. Xác nhận &nbsp; / &nbsp; <span>3. Gửi file</span></p>
<section class="panel"><h1 id="title">Sắp kết nối xong</h1>
<p id="status" role="status" aria-live="polite">Đang chờ máy tính xác nhận</p>
<p id="hint" class="muted">Bấm Cho phép trên máy tính để tiếp tục. Yêu cầu tự hết hạn sau 60 giây.</p>
<div id="controls" hidden>
<input id="files" type="file" multiple hidden>
<button id="pick" type="button">Thêm file</button>
<p id="selection" class="muted" role="status">Bạn có thể chọn nhiều file cùng lúc.</p>
<button id="send" class="primary" type="button" disabled hidden>Gửi file</button>
<ul id="queue" aria-label="File đã chọn"></ul>
<p id="queue-note" class="muted" hidden></p>
</div>
<p id="summary" role="status" aria-live="polite" hidden></p>
<div id="results" aria-label="Kết quả gửi file"></div></section>
<p class="muted">Giữ trang này mở khi gửi. Mỗi file tối đa 5 GiB.</p>
<details><summary>Kết nối và quyền riêng tư</summary><p id="privacy"></p>
<p>Máy tính có thể ngắt kết nối bất cứ lúc nào. File chỉ được lưu sau khi nhận đủ dữ liệu.</p></details>
</main><script nonce="__NONCE__">
'use strict';
const sid=__SESSION_JSON__;
history.replaceState(null,'','/');
const el=id=>document.getElementById(id);
const statusEl=el('status'),controls=el('controls'),files=el('files'),send=el('send'),pick=el('pick'),results=el('results');
const queue=el('queue'),selection=el('selection'),summary=el('summary'),title=el('title'),hint=el('hint'),badge=el('badge');
const queueNote=el('queue-note'),previewLimit=30;
let approved=false,busy=false,stopped=false,active=null,selected=[],pollFailures=0,uncertain=false;
el('privacy').textContent=location.protocol==='https:'?
 'HTTPS đang bật. Đối chiếu fingerprint chứng chỉ với máy tính trước khi gửi.':
 'HTTP không mã hóa. Chỉ dùng trên mạng riêng mà bạn tin cậy; người trong mạng có thể đọc hoặc sửa dữ liệu.';
function sizeText(bytes){let value=bytes;for(const unit of ['B','KiB','MiB','GiB','TiB']){
 if(value<1024||unit==='TiB')return (unit==='B'?String(value):value.toFixed(1))+' '+unit;value/=1024;}}
function buttons(){send.disabled=!approved||busy||stopped||uncertain||!selected.length;pick.disabled=!approved||busy||stopped||uncertain;}
function stop(message){stopped=true;approved=false;controls.hidden=true;badge.textContent='Đã ngắt';title.textContent='Kết nối đã kết thúc';
 statusEl.textContent=message;hint.textContent='Trên máy tính, tạo QR mới rồi quét lại để tiếp tục.';buttons();if(active)active.abort();}
async function poll(){
 if(stopped)return;
 const controller=new AbortController(),timer=setTimeout(()=>controller.abort(),10000);
 try{
  const response=await fetch('/status',{headers:{'X-Session':sid},cache:'no-store',signal:controller.signal});
  if([403,404,429].includes(response.status)){stop('Phiên đã hết hạn, bị từ chối hoặc đã được ngắt trên máy tính.');return;}
  if(response.status!==200&&response.status!==202)throw new Error('connection');
  const data=await response.json();
  if(!['pending','approved'].includes(data.status))throw new Error('response');
  pollFailures=0;uncertain=false;approved=data.status==='approved';controls.hidden=!approved;
  badge.textContent=approved?'Đã kết nối':'Chờ xác nhận';
  title.textContent=approved?'Gửi file đến máy tính':'Sắp kết nối xong';
  statusEl.textContent=approved?'Máy tính đã cho phép nhận file.':'Đang chờ máy tính xác nhận';
  hint.textContent=approved?'Chọn file, kiểm tra danh sách rồi bấm Gửi.':'Bấm Cho phép trên máy tính để tiếp tục. Yêu cầu tự hết hạn sau 60 giây.';
  buttons();
 }catch(error){
  uncertain=true;pollFailures++;buttons();
  statusEl.textContent='Đang kiểm tra lại kết nối…';
  if(pollFailures>=3)stop('Không thể liên lạc với máy tính. Kiểm tra Wi-Fi và ứng dụng trên PC.');
 }finally{clearTimeout(timer);if(!stopped)setTimeout(poll,1500);}
}
pick.addEventListener('click',()=>{if(approved&&!busy&&!stopped&&!uncertain)files.click();});
files.addEventListener('change',()=>{
 if(busy||stopped)return;
 selected=Array.from(files.files);queue.replaceChildren();
 for(const file of selected.slice(0,previewLimit)){
  const row=document.createElement('li');
  const name=document.createElement('div');name.className='filename';name.textContent=file.name;
  const size=document.createElement('span');size.textContent=sizeText(file.size)+(file.size>5*1024**3?' · Vượt quá giới hạn 5 GiB':'');
  if(file.size>5*1024**3)size.className='error';row.append(name,size);queue.append(row);
 }
 queueNote.hidden=selected.length<=previewLimit;
 queueNote.textContent=queueNote.hidden?'':'Đang xem '+previewLimit+' / '+selected.length+' file. Nút Gửi gửi toàn bộ file đã chọn.';
 selection.textContent=selected.length?selected.length+' file · '+sizeText(selected.reduce((total,file)=>total+file.size,0)):'Bạn có thể chọn nhiều file cùng lúc.';
 pick.textContent=selected.length?'Chọn lại file':'Thêm file';send.textContent='Gửi '+selected.length+' file';send.hidden=!selected.length;buttons();
});
function upload(file,bar,result){return new Promise((resolve,reject)=>{
 const xhr=new XMLHttpRequest();active=xhr;xhr.open('POST','/upload');xhr.timeout=__UPLOAD_TIMEOUT_MS__;
 xhr.setRequestHeader('X-Session',sid);xhr.setRequestHeader('X-Filename',encodeURIComponent(file.name));
 xhr.setRequestHeader('Content-Type','application/octet-stream');
 xhr.upload.onprogress=event=>{if(event.lengthComputable){bar.value=Math.round(event.loaded/event.total*100);
  result.textContent=event.loaded===event.total?'Đã gửi dữ liệu · Chờ máy tính lưu file…':'Đang gửi · '+bar.value+'%';}};
 xhr.onload=()=>{active=null;let data;try{data=JSON.parse(xhr.responseText);}catch(error){reject(new Error('Không rõ máy tính đã lưu file chưa. Kiểm tra thư mục nhận trước khi gửi lại.'));return;}
  if(xhr.status===201&&typeof data.name==='string'){bar.value=100;resolve(data.name);}else{
   if([403,429].includes(xhr.status))stop('Máy tính đã ngắt hoặc phiên đã hết hạn.');
   reject(new Error(data.error||'Không thể gửi file.'));}};
 const uncertainMessage='Chưa xác nhận được kết quả. Kiểm tra file trên PC trước khi gửi lại.';
 xhr.onerror=()=>{active=null;reject(new Error(uncertainMessage));};
 xhr.ontimeout=()=>{active=null;reject(new Error('Hết thời gian gửi. '+uncertainMessage));};
 xhr.onabort=()=>{active=null;reject(new Error('Đã ngắt kết nối. '+uncertainMessage));};
 try{xhr.send(file);}catch(error){active=null;reject(new Error('Không thể đọc hoặc gửi file.'));}
});}
send.addEventListener('click',async()=>{
 if(!approved||busy||stopped||uncertain||!selected.length)return;
 busy=true;buttons();files.disabled=true;results.replaceChildren();queue.replaceChildren();queueNote.hidden=true;
 const batch=selected.slice();let completed=0,failed=0;summary.hidden=false;
 try{for(const [index,file] of batch.entries()){
  summary.textContent='Đang xử lý file '+(index+1)+' / '+batch.length;
  const row=document.createElement('li');
  const name=document.createElement('div');name.className='filename';name.textContent=file.name;
  const bar=document.createElement('progress');bar.max=100;bar.value=0;bar.setAttribute('aria-label','Tiến trình gửi '+file.name);
  const result=document.createElement('p');result.className='result';result.textContent='Đang gửi…';
  row.append(name,bar,result);results.append(row);
  if(stopped){result.textContent='Chưa gửi: Phiên đã ngắt.';result.className='result error';failed++;continue;}
  if(file.size>5*1024**3){result.textContent='Lỗi: File vượt quá 5 GiB.';result.className='result error';failed++;continue;}
  try{const saved=await upload(file,bar,result);result.textContent='Xong · '+saved;result.className='result ok';completed++;}
  catch(error){result.textContent='Lỗi: '+error.message;result.className='result error';failed++;}
 }}finally{
  busy=false;selected=[];files.value='';files.disabled=false;send.hidden=true;pick.textContent='Gửi thêm file';
  selection.textContent='Chọn nhóm file mới để tiếp tục.';summary.textContent='Đã lưu '+completed+' / '+batch.length+' file'+(failed?' · '+failed+' file chưa xác nhận thành công.':'.');
  buttons();
 }
});
poll();
</script></body></html>
'''.replace('__UPLOAD_TIMEOUT_MS__', str(SESSION_SECONDS * 1000))


def smoke_test(output: Path):
    """Exercise the real desktop widgets and network code in the packaged executable."""
    import tkinter as tk
    from tkinter import ttk
    from desktop import PhoneDropApp
    from tls_support import create_tls_context
    import tempfile
    from urllib.request import Request, urlopen
    from unittest.mock import patch

    def click_named(parent, name):
        for widget in parent.winfo_children():
            if isinstance(widget, ttk.Button) and widget.cget('text') == name:
                widget.invoke()
                return True
            if click_named(widget, name):
                return True
        return False

    with tempfile.TemporaryDirectory() as directory:
        context, fingerprint, certificate = create_tls_context('127.0.0.1', Path(directory))
        state = State(Path(directory) / 'received')
        root = tk.Tk()
        ui = PhoneDropApp(root, state, MOBILE_HTML, autostart=False)
        root.update()
        assert ui.server is None and not state.enabled and not state.token
        assert not ui.qr_rim.winfo_manager()
        assert ui.action.winfo_rooty() + ui.action.winfo_height() <= ui.canvas.winfo_rooty() + ui.canvas.winfo_height()
        ui.ip = '192.168.1.2'
        ui.open_settings()
        root.update()
        assert click_named(ui.settings, 'Áp dụng')
        assert ui.server is None and not state.enabled
        state.enabled = True
        state.rotate()
        server = PhoneDropServer(('127.0.0.1', 0), state, MOBILE_HTML, allow_loopback=True)
        worker = threading.Thread(target=server.serve_forever, kwargs={'poll_interval': .05}, daemon=True)
        worker.start()
        ui.server, ui.worker = server, worker
        try:
            ui.refresh()
            root.update()
            assert root.title() == f'PhoneDrop {APP_VERSION}'
            assert ui.photo and ui.photo.width() > 0 and context and certificate.exists()
            ui.open_settings()
            root.update()
            assert ui.settings is not None
            assert click_named(ui.settings, 'Hủy')
            token = state.token
            for _ in range(12):
                with urlopen(server.origin + '/', timeout=5) as response:
                    assert response.status == 200
            assert state.token == token and state.session is None and not state.failures
            ui.copy_link()
            assert root.clipboard_get() == server.origin + '/?t=' + token
            with urlopen(server.origin + '/?t=' + state.token, timeout=5) as response:
                assert response.status == 200
            ui.refresh()
            root.update()
            assert ui.dialog is not None
            assert click_named(ui.dialog, 'Cho phép')
            sid = state.session.sid
            assert state.session.status == 'approved'
            progress_upload = state.begin_upload(sid, '127.0.0.1', 'progress.txt', total=4)
            state.write_upload(progress_upload, b'ab')
            ui.refresh()
            root.update()
            assert int(ui.progress['value']) == 50
            state.cancel_upload(progress_upload)
            request = Request(server.origin + '/upload', data=b'PhoneDrop smoke test', method='POST',
                              headers={'X-Session': sid, 'X-Filename': 'smoke.txt',
                                       'Content-Type': 'application/octet-stream', 'Origin': server.origin})
            with urlopen(request, timeout=5) as response:
                assert response.status == 201
            ui.refresh()
            root.update()
            assert (state.folder / 'smoke.txt').read_bytes() == b'PhoneDrop smoke test'
            assert len(ui.table.get_children()) == 1
            root.geometry('640x500')
            root.update()
            assert ui.layout == 'stacked'
            assert ui.action.winfo_width() > 100
            assert ui.action.winfo_rooty() + ui.action.winfo_height() <= ui.canvas.winfo_rooty() + ui.canvas.winfo_height()
            assert ui.canvas.bbox('all')[3] > ui.canvas.winfo_height()
            ui.connection_action()
            assert state.session is None
            revoked = state.token
            session = state.join(revoked, '127.0.0.1', 'smoke')
            state.set_state(session.sid, 'approved')
            unfinished = state.begin_upload(session.sid, '127.0.0.1', 'unfinished.txt', total=10)
            state.write_upload(unfinished, b'a')
            ui.stop_button.invoke()
            root.update()
            assert ui.server is None and not state.enabled and not state.token
            assert not unfinished.part.exists() and (state.folder / 'smoke.txt').exists()
            assert server.fileno() == -1 and not worker.is_alive()
            assert str(ui.copy_button['state']) == 'disabled'
            # Only the address restriction is adapted for the CI loopback host.
            def loopback_server(address, *args, **kwargs):
                return PhoneDropServer(address, *args, allow_loopback=True, **kwargs)
            ui.ip = '127.0.0.1'
            with patch('desktop.discover_lan_ips', return_value=['127.0.0.1']), \
                 patch('desktop.lan_ipv4', return_value=True), \
                 patch('desktop.PhoneDropServer', side_effect=loopback_server):
                ui.action.invoke()
            assert ui.server is not None and state.enabled and state.token != revoked
            with urlopen(ui.server.origin + '/', timeout=5) as response:
                assert response.status == 200
        finally:
            ui.close()
    output.write_text(json.dumps({'ok': True, 'version': APP_VERSION, 'python': sys.version.split()[0],
                                  'tk': True, 'qr': True, 'tls': bool(fingerprint),
                                  'desktop_ui': True, 'http_upload': True,
                                  'receive_toggle': True, 'connection_page': True}), encoding='utf-8')


def main():
    import tkinter as tk
    from tkinter import messagebox
    from desktop import PhoneDropApp
    root = tk.Tk()
    try:
        state = State(Path.home() / 'Downloads' / 'PhoneDrop')
    except OSError:
        messagebox.showerror('PhoneDrop', 'Không thể tạo thư mục Downloads/PhoneDrop.', parent=root)
        root.destroy()
        return
    PhoneDropApp(root, state, MOBILE_HTML)
    root.mainloop()


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] == '--self-test':
        smoke_test(Path(sys.argv[2]))
    else:
        main()
