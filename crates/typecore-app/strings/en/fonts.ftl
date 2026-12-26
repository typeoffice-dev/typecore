app-fonts-replacement-row = { $name } → { $replacement }

app-fonts-not-drawn = Not drawn

app-fonts-unread-row = { $name } · { $reason }

app-fonts-unread-hint = Text set in these fonts is drawn with the app's fonts.

app-fonts-unread-compressed = The font is compressed in a way the app cannot read.

app-fonts-unread-malformed = The font file is damaged.

app-fonts-unread-not-a-font = The file is not a font file.

app-fonts-unread-bare = Not used, because the font is not saved in the embedded font format.

app-fonts-unread-too-large = Not used, because the embedded fonts are too many or too large.

app-fonts-installed-title = Drawn with fonts installed on this computer

app-fonts-installed-hint = On a computer without these fonts, other fonts are used and the layout may look different.

app-fonts-installed-turn-off = Turn off in Settings

app-fonts-place-address = { $address }

app-fonts-place-github = the { $repo } repository on GitHub ({ $address })

app-fonts-place-repo = the { $repo } repository on GitHub

app-fonts-place-more = { $more ->
        [0] { $first }
       *[other] { $first } and { $more } more
    }

app-fonts-place-unknown = an unknown place

app-fonts-place-mirror = the mirror { $address }

app-fonts-place-page = this page's server ({ $address })

app-fonts-place-page-bare = this page's server

app-fonts-download = Download

app-fonts-later = Later

app-fonts-cancel = Cancel

app-fonts-retry = Try Again

app-fonts-downloading-message = Downloading the { $set ->
   *[other] { $name }
} set · { NUMBER($received, minimumFractionDigits: 1, maximumFractionDigits: 1) }/{ NUMBER($total, minimumFractionDigits: 1, maximumFractionDigits: 1) } MB · from { $place }

app-fonts-failed-message = The { $set ->
   *[other] { $name }
} set ({ $size } MB) could not be downloaded from { $place }. { $reason }

app-fonts-confirm-title = Some fonts have not been downloaded

app-fonts-confirm-addresses = { $addresses }

app-fonts-confirm-start = Start Anyway

app-fonts-confirm-download-start = Download and Start

app-fonts-confirm-export = Export Anyway

app-fonts-confirm-download-export = Download and Export

app-fonts-confirm-print = Print Anyway

app-fonts-confirm-download-print = Download and Print

app-fonts-column-name = Font

app-fonts-column-size = Size

app-fonts-column-state = State

app-fonts-state-included = Included in the app

app-fonts-state-downloaded = Downloaded

app-fonts-state-not-downloaded = Not downloaded

app-fonts-state-downloading = Downloading

app-fonts-delete = Delete

app-fonts-set-row = { $name } ({ $family })

app-fonts-set-base = Base fonts (Latin, Arabic, Hebrew, Devanagari, Thai, math)

app-fonts-set-sans-kr = Korean Gothic

app-fonts-set-sans-jp = Japanese Gothic

app-fonts-set-sans-sc = Simplified Chinese Gothic

app-fonts-set-sans-tc = Traditional Chinese Gothic

app-fonts-set-serif-kr = Korean Serif

app-fonts-set-serif-jp = Japanese Serif

app-fonts-set-serif-sc = Simplified Chinese Serif

app-fonts-set-serif-tc = Traditional Chinese Serif
