-- Arguments: the deck, the PDF, the saved copy, the job folder's name, the copy's file name. Opens
-- the deck, saves it as PDF, then saves it as a PPTX copy, and closes the copy by its name (the
-- presentation takes the copy's name when it is saved). The presentation used is the open one
-- whose full name holds the job folder, never the active one.
on run argv
	set deckFile to POSIX file (item 1 of argv)
	set pdfFile to POSIX file (item 2 of argv)
	set copyFile to POSIX file (item 3 of argv)
	set jobName to item 4 of argv
	set copyName to item 5 of argv
	with timeout of 150 seconds
		tell application "Microsoft PowerPoint"
			open deckFile
			set p to missing value
			set fullNames to full name of every presentation
			set names to name of every presentation
			repeat with i from 1 to count of fullNames
				if (item i of fullNames as text) contains jobName then set p to presentation (item i of names as text)
			end repeat
			if p is missing value then error "the deck did not open" number 1001
			save p in pdfFile as save as PDF
			save p in copyFile as save as Open XML presentation
			set q to presentation copyName
			if (full name of q) does not contain jobName then error "the presentation saved is no longer this job's" number 1002
			close q saving no
			return "saved"
		end tell
	end timeout
end run
