import json
import os
import queue
import threading
import tkinter as tk
from tkinter import ttk, filedialog, messagebox, scrolledtext
from pathlib import Path
import engine as ai

db = Path(os.getenv("LOCALAPPDATA", Path.home()))/"MoruStudio"/"sessions.json"
db.parent.mkdir(exist_ok=True)
sessions = json.loads(db.read_text(encoding="utf8")) if db.exists() else []
root = tk.Tk()
root.title("모루  ·  AI 작업실")
root.geometry("1100x760")
root.minsize(920, 620)
root.option_add("*Font", "{Malgun Gothic} 10")
root.configure(bg="#f5f6fa")
nav = tk.Frame(root, bg="#172539", width=235)
nav.pack(side="left", fill="y")
nav.pack_propagate(False)
main = tk.Frame(root, bg="#f5f6fa")
main.pack(fill="both", expand=True, padx=24, pady=18)
events = queue.Queue()
busy = False
current = None


def save():
    temp = db.with_suffix(".tmp")
    temp.write_text(json.dumps(sessions, ensure_ascii=False), encoding="utf8")
    temp.replace(db)


def button(parent, label, action, color="#394e68"):
    return tk.Button(parent, text=label, command=action, relief="flat", bg=color,
                     fg="white", cursor="hand2", padx=12, pady=7)


def choose():
    if busy:
        return
    path = filedialog.askdirectory(title="작업할 폴더를 선택하세요")
    if path:
        sessions.insert(0, dict(folder=path, title="새 대화", messages=[], count=0))
        save()
        refresh()
        show(0)


def refresh():
    history.delete(0, "end")
    for s in sessions:
        history.insert("end", Path(s["folder"]).name + "  /  " + s["title"][:13])


def append(title, body):
    log.configure(state="normal")
    log.insert("end", title+"\n", "title")
    log.insert("end", body+"\n\n")
    log.see("end")
    log.configure(state="disabled")


def show(i):
    global current
    if busy:
        return
    current = sessions[i]
    heading.set(current["folder"])
    log.configure(state="normal")
    log.delete("1.0", "end")
    log.configure(state="disabled")
    for pair in current["messages"]:
        append(*pair)
    if not current["messages"]:
        append("무엇을 만들어 볼까요?", "예를 들어 ‘우리 가게 예약 페이지를 만들고 싶어. 어떤 방식이 좋을까?’라고 물어보세요.")
    status.set("대화 준비 완료")
    history.selection_clear(0, "end")
    history.selection_set(i)
    entry.focus_set()


def providers(event=None):
    options = ai.models() if provider.get()=="Codex" else ["sonnet", "opus", "haiku"]
    model.configure(values=["기본 모델"] + options)
    model.current(0)


def send():
    global busy
    if busy:
        return
    if current is None:
        choose()
        if current is None:
            return
    request = entry.get("1.0", "end").strip()
    if not request:
        return
    path = current["folder"]
    if not Path(path).is_dir():
        return messagebox.showerror("폴더 없음", "새 대화에서 폴더를 다시 선택하세요.")
    write = mode.current()==1
    if write and not messagebox.askokcancel("작업 시작", f"{path}\n이 폴더의 파일을 수정합니다. 중요한 자료는 먼저 백업하세요.\n설계와 구현, 보안 검토에 여러 번 AI를 호출합니다."):
        return
    number = 0
    if write:
        number = 1 + sum(s["count"] for s in sessions if s["folder"] == path)
        current["count"] += 1
    if not current["messages"]:
        current["title"] = request.splitlines()[0]
        refresh()
    context = "\n".join(a+" "+b for a,b in current["messages"])[-10000:]
    context = "이전 기록\n"+context+"\n현재 요청\n"+request
    label = "나  ·  "+provider.get()+"  /  "+model.get()+"  /  "+effort.get()
    current["messages"].append([label, request])
    append(label, request)
    save()
    entry.delete("1.0", "end")
    busy = True
    history.configure(state="disabled")
    start.configure(state="disabled")
    args = (path, "" if not model.current() else model.get(), effort.get(), context, number,
            lambda *msg: events.put(msg), ai.invoke if provider.get()=="Codex" else ai.claude)

    def worker():
        try:
            ok = ai.workflow(*args)
        except Exception as exc:
            events.put(("오류", str(exc)))
            ok = False
        events.put((None, ok))
    threading.Thread(target=worker, daemon=True).start()


def poll():
    global busy
    while not events.empty():
        msg = events.get()
        if msg[0] is None:
            busy = False
            start.configure(state="normal")
            history.configure(state="normal")
            status.set("응답 완료  ·  마지막 보고서를 확인하세요" if msg[1] else "일부 단계 실패  ·  변경 사항을 확인하세요")
        elif len(msg)==1:
            if "진행 중" in msg[0]:
                status.set(msg[0])
            else:
                status.set(status.get().split("  ·  ")[0]+"  ·  "+msg[0])
            if msg[0].startswith("변경"):
                append("파일", msg[0])
                current["messages"].append(("파일", msg[0]))
        else:
            current["messages"].append(msg)
            append(*msg)
            save()
    root.after(120, poll)


def share():
    if current and current["messages"]:
        last = current["messages"][-1][-1]
        if messagebox.askyesno("마지막 답변 복사", "공유 전 개인정보와 경로를 확인하세요.\n\n"+last[:300]+"\n\n마지막 답변 전체를 복사할까요?"):
            root.clipboard_clear()
            root.clipboard_append(last)


tk.Label(nav,text="모루   /   STUDIO",bg="#172539",fg="white",font=("Malgun Gothic",16,"bold")).pack(pady=24)
button(nav,"＋   폴더 선택 · 새 대화",choose,"#126e63").pack(fill="x",padx=14)
history = tk.Listbox(nav,bg="#172539",fg="#dee8f7",selectbackground="#394e68",borderwidth=0,
                     highlightthickness=0,activestyle="none",exportselection=False)
history.pack(fill="both",expand=True,padx=14,pady=20)
history.bind("<<ListboxSelect>>",lambda e: show(history.curselection()[0]) if history.curselection() else None)
button(nav,"자동 에이전트 보기",lambda: messagebox.showinfo("개발 도우미","같은 폴더에서 개발 3회마다 유지보수를 실행합니다.\n\n"+"\n\n".join(k+"\n"+v for k,v in ai.ROLES.items()))).pack(fill="x",padx=14,pady=14)
heading = tk.StringVar(value="작업할 폴더를 선택하세요")
tk.Label(main,textvariable=heading,bg="#f5f6fa",fg="#172539",font=("Malgun Gothic",13,"bold"),anchor="w").pack(fill="x")
bar = tk.Frame(main,bg="#f5f6fa")
bar.pack(fill="x",pady=12)


def combo(values,width):
    c = ttk.Combobox(bar,values=values,state="readonly",width=width)
    c.current(0)
    c.pack(side="left",padx=(0,7))
    return c


provider = combo(["Claude Code","Codex"],14)
model = combo(["기본 모델"],21)
provider.bind("<<ComboboxSelected>>",providers)
providers()
effort = combo(list(ai.EFFORT),9)
mode = combo(["상담 · 읽기","개발 · 수정"],13)
button(bar,"답변 복사",share).pack(side="right")
status = tk.StringVar(value="처음에는 읽기 모드로 시작합니다")
tk.Label(main,textvariable=status,bg="#def2ed",fg="#12584c",anchor="w",padx=14,pady=9).pack(fill="x")
log = scrolledtext.ScrolledText(main,wrap="word",relief="flat",padx=20,pady=14,height=10,fg="#253449",spacing2=4)
log.pack(fill="both",expand=True,pady=10)
log.tag_configure("title",foreground="#117568",font=("Malgun Gothic",11,"bold"))
append("모루에 오신 걸 환영합니다","왼쪽에서 작업 폴더를 선택하고 아래에 원하는 일을 적어 주세요.")
tk.Label(main,text="선택한 AI에 요청과 관련 파일 내용이 전달될 수 있습니다. 대화 기록은 이 PC에 저장됩니다.",bg="#f5f6fa",fg="#536177").pack(anchor="w")
composer = tk.Frame(main,bg="#f5f6fa")
composer.pack(fill="x")
entry = tk.Text(composer,height=4,wrap="word",relief="flat",padx=12,pady=10)
entry.pack(fill="x",side="left",expand=True)
start = button(composer,"보내기 ↗",send,"#126e63")
start.pack(side="right",padx=8)
entry.bind("<Control-Return>",lambda e: (send(),"break")[1])
refresh()
if sessions:
    show(0)
root.protocol("WM_DELETE_WINDOW",lambda: messagebox.showinfo("작업 중","응답이 끝난 뒤 닫아 주세요.") if busy else root.destroy())
poll()
root.mainloop()

