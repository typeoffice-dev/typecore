# What a fix does, by its kind (agent-authoring.md 「진단 레코드」 `fixes`): the text of the fix
# kinds the shared mechanisms make. A placeable is source text shown as written.
fix-rename-prop = rename { $prop } to { $name }
fix-write-with-unit = write { $value } as { $text }
fix-clamp-value = clamp { $prop } to { $bound }
fix-remove-inherited = remove { $prop }, the value it inherits
fix-name-theme-color = name the theme color { $slot }
fix-use-default-design = use the default design { $design }
fix-replace-value = write { $wanted } in place of { $actual }
fix-import-by-name = import the package by its name
fix-wrap-in = wrap it in { $wrapper }
fix-read-instead = read { $choice }
fix-read-column = read the column { $column }
fix-read-as-encoding = read { $path } as { $encoding }
