// 지정한 프로세스의 일반 창 번호·폭·높이·화면에 보이는지(1 또는 -)를 출력한다. scripts/design/app_shot.sh 가 쓴다.
import CoreGraphics
// 지정한 프로세스 번호의 일반 창 번호만 찾는다(사용자가 켜 둔 같은 이름 앱을 잡지 않게).
let pid = Int(CommandLine.arguments[1])!
let list = CGWindowListCopyWindowInfo([.optionAll], kCGNullWindowID) as! [[String: Any]]
for w in list where (w[kCGWindowOwnerPID as String] as? Int) == pid && (w[kCGWindowLayer as String] as? Int) == 0 {
  let b = w[kCGWindowBounds as String] as! [String: Any]
  print(w[kCGWindowNumber as String]!, b["Width"]!, b["Height"]!, w[kCGWindowIsOnscreen as String] ?? "-")
}
