#--- {"source": "'é' \\\n  ' b' \\\n  \"  c#{d \\\n ' e'}\" \\\n  ' '\n\"a \\\n  b\"\n\"a\" 'b \\\n ' \\\n' c'\n"}
#--- {"config": {"EnforcedStyle": "leading"}, "source": "'é ' \\\n  ' b  '   \\\n  \"  c#{d \\\n ' e'}\" \\\n  ' '\na('b ' \\\n  'c')\n"}
#--- {"why": "RuboCop counts from the file on disk, and looks for `\\n` after the backslash.", "source": "a 'b' \\\r\n  ' c' \\\n  ' d'\n"}
#--- {"source": "%q(a b)\\\n\" \" # rubocop:disable Layout/LineContinuationLeadingSpace\n'a' \\\n  ' b'\n"}
