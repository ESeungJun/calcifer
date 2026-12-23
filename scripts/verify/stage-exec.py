"""본체인 척하기(이슈 320): 도우미 소켓에 등록 줄을 써 두고 본체 실행 파일로 exec 한다. stage-gate.sh 가 부른다.

쓰는 법: python3 -I stage-exec.py <도우미 앱> <본체 실행 파일> <단계 표> <도우미 서버 pid> <버전>
도우미를 잠깐 멈춰 두어, 연결을 받을 때는 이미 본체가 된 가장 나쁜 때를 만든다.
"""
import hashlib
import json
import os
import signal
import socket
import subprocess
import sys
import time

helper, main, token, server, version = sys.argv[1:]
server = int(server)
# 소켓 자리는 desktop_helper::socket_path 와 같다
tmp = subprocess.check_output(["getconf", "DARWIN_USER_TEMP_DIR"], text=True).strip()
name = hashlib.sha256(helper.encode() + b"\0" + version.encode()).hexdigest()[:8]

os.kill(server, signal.SIGSTOP)
if os.fork() == 0:  # 본체로 갈아탄 뒤 도우미를 다시 돌린다
    time.sleep(1.5)
    os.kill(server, signal.SIGCONT)
    os._exit(0)
s = socket.socket(socket.AF_UNIX)
s.connect(os.path.join(tmp, f"calcifer-desktop-{name}.sock"))
s.sendall((json.dumps({"register": token, "apps": ["com.example.nothing"]}) + "\n").encode())
s.set_inheritable(True)
# 본체(시험용)는 표준 입력을 기다리며 살아 있는다: 쓰는 쪽을 함께 물려준 파이프라 끝나지 않는다
r, w = os.pipe()
os.dup2(r, 0)
os.set_inheritable(w, True)
os.execv(main, [main, "x", "[]"])
