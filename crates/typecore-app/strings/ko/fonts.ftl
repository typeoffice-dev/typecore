app-fonts-replacement-row = { $name } → { $replacement }

app-fonts-not-drawn = 그리지 않음

app-fonts-unread-row = { $name } · { $reason }

app-fonts-unread-hint = 이 글꼴로 지정한 글자는 앱의 글꼴로 그립니다.

app-fonts-unread-compressed = 앱이 풀 수 없는 방식으로 압축된 글꼴입니다.

app-fonts-unread-malformed = 글꼴 파일이 손상되었습니다.

app-fonts-unread-not-a-font = 글꼴 파일이 아닙니다.

app-fonts-unread-bare = 포함 글꼴 형식으로 저장되지 않아 쓰지 않습니다.

app-fonts-unread-too-large = 포함된 글꼴이 너무 많거나 커서 쓰지 않습니다.

app-fonts-installed-title = 이 컴퓨터에 설치된 글꼴로 그렸습니다

app-fonts-installed-hint = 이 글꼴이 없는 컴퓨터에서는 다른 글꼴로 그려 배치가 다르게 보일 수 있습니다.

app-fonts-installed-turn-off = 설정에서 끄기

app-fonts-place-address = { $address }

app-fonts-place-github = GitHub의 { $repo } 저장소({ $address })

app-fonts-place-repo = GitHub의 { $repo } 저장소

app-fonts-place-more = { $more ->
        [0] { $first }
       *[other] { $first } 외 { $more }곳
    }

app-fonts-place-unknown = 알 수 없는 곳

app-fonts-place-mirror = 미러 { $address }

app-fonts-place-page = 이 페이지의 서버({ $address })

app-fonts-place-page-bare = 이 페이지의 서버

app-fonts-download = 받기

app-fonts-later = 나중에

app-fonts-cancel = 취소

app-fonts-retry = 다시 시도

app-fonts-downloading-message = { $name }{ $set ->
    [serif-kr] 를
    [serif-jp] 를
    [serif-sc] 를
    [serif-tc] 를
   *[other] 을
} 받는 중 · { NUMBER($received, minimumFractionDigits: 1, maximumFractionDigits: 1) }/{ NUMBER($total, minimumFractionDigits: 1, maximumFractionDigits: 1) } MB · { $place }에서

app-fonts-failed-message = { $place }에서 { $name }({ $size } MB){ $set ->
    [serif-kr] 를
    [serif-jp] 를
    [serif-sc] 를
    [serif-tc] 를
   *[other] 을
} 받지 못했습니다. { $reason }

app-fonts-confirm-title = 받지 않은 글꼴이 있습니다

app-fonts-confirm-addresses = { $addresses }

app-fonts-confirm-start = 그대로 시작

app-fonts-confirm-download-start = 받고 시작

app-fonts-confirm-export = 그대로 내보내기

app-fonts-confirm-download-export = 받고 내보내기

app-fonts-confirm-print = 그대로 인쇄

app-fonts-confirm-download-print = 받고 인쇄

app-fonts-column-name = 글꼴

app-fonts-column-size = 크기

app-fonts-column-state = 상태

app-fonts-state-included = 앱에 포함

app-fonts-state-downloaded = 받음

app-fonts-state-not-downloaded = 받지 않음

app-fonts-state-downloading = 받는 중

app-fonts-delete = 지우기

app-fonts-set-row = { $name }({ $family })

app-fonts-set-base = 기본 글꼴(라틴, 아랍어, 히브리어, 데바나가리, 태국어, 수식)

app-fonts-set-sans-kr = 한국어 고딕

app-fonts-set-sans-jp = 일본어 고딕

app-fonts-set-sans-sc = 중국어 간체 고딕

app-fonts-set-sans-tc = 중국어 번체 고딕

app-fonts-set-serif-kr = 한국어 명조

app-fonts-set-serif-jp = 일본어 명조

app-fonts-set-serif-sc = 중국어 간체 명조

app-fonts-set-serif-tc = 중국어 번체 명조
