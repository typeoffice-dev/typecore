# Why a page could not be drawn or a document could not be read or built, in the words that
# name no product's documents: a font a page waits for, the source's problems, a package
# protected with a password, a package past the read limits, and anything else.
panels-reason-slide-waiting = It was not drawn because its font is missing.
panels-reason-source = { $count ->
        [one] The source has one problem.
       *[other] The source has { $count } problems.
    }
panels-reason-encrypted = The file is protected with a password.
panels-reason-wrong-password = The password is incorrect.
panels-reason-integrity = The file may have been changed without permission or damaged.
panels-reason-encryption-unsupported = The file is encrypted in a way that is not supported.
panels-reason-encryption-damaged = The encrypted file is damaged.
panels-reason-needs-repair = The file needs repair before it can be opened.
panels-reason-read-failed = The file could not be read.
panels-reason-too-large = The file is larger than the { $size } MB that can be opened.
panels-reason-too-much-content = The file holds more content than can be read ({ $size } MB).
panels-reason-too-many-parts = The file is made of more parts than can be read.
panels-reason-part-name-too-long = The file contains a name that is too long to read.
panels-reason-unknown = An unexpected problem occurred.
