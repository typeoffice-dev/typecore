-- Prints, for every shape on every slide, its name, how many characters PowerPoint counts in
-- its text, and each word PowerPoint's text range divides it into, the words separated by
-- the unit separator (ASCII 31) so a word's own trailing space survives.
-- The deck is found among the open presentations by its name, never taken as the active
-- presentation, and closed by that name without saving.
-- Usage: osascript read_words.applescript <deck.pptx> <deck file name>
on run argv
	set deckPath to POSIX file (item 1 of argv)
	set expectedName to item 2 of argv
	set sep to ASCII character 31
	set report to ""
	tell application "Microsoft PowerPoint"
		with timeout of 100 seconds
			open deckPath
			set thePres to missing value
			set names to name of every presentation
			repeat with i from 1 to count of names
				if (item i of names as text) is expectedName then set thePres to presentation expectedName
			end repeat
			if thePres is missing value then error "no open presentation is named " & expectedName
			repeat with s from 1 to (count of slides of thePres)
				set theSlide to slide s of thePres
				repeat with i from 1 to (count of shapes of theSlide)
					set theShape to shape i of theSlide
					set tr to text range of text frame of theShape
					set charCount to count of characters of tr
					set wordCount to count of words of tr
					set line_ to (name of theShape) & tab & charCount & tab & wordCount & tab
					repeat with k from 1 to wordCount
						set line_ to line_ & (content of word k of tr) & sep
					end repeat
					set report to report & line_ & linefeed
				end repeat
			end repeat
			if name of thePres is not expectedName then error "the presentation read is no longer " & expectedName
			close thePres saving no
		end timeout
	end tell
	return report
end run
