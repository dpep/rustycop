#--- {"source": "$a\n$a = 1\n$stdout\n$1\n$_\n$LOAD_PATH\n$a ||= 1\n$a, $b = 1\n\"#$a\"\nalias $c $a\n"}
#--- {"source": "$a\n$b\n", "config": {"AllowedVariables": ["$a"]}}
