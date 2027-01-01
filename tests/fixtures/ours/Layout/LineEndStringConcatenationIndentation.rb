#--- {"source": "a = 'é' \\\n  'b' \\\n    'c'\na('é' \\\n  'b' \\\n  'c', d: 'b' \\\n 'c')\n'a' \\\n'b' \\\n  'c'\na { 'b' \\\n 'c' }\na { b; _1; 'b' \\\n 'c' }\na { _1 'b' \\\n 'c' }\n\"a\" \"b#{c}\" \\\n'd'\n"}
#--- {"config": {"EnforcedStyle": "indented"}, "source": "a = 'b' \\\n  'c'\na = 'b' \\\n    'c' \\\n      'd' \\\n      'e' \\\n  'f'\na(é: 'b' \\\n  'c', \\\n  d: 'b' \\\n  'c')\n\ta = 'b' \\\n\t'c'\n"}
#--- {"config": {"IndentationWidth": 4}, "source": "a 'b' \\\n  'c'\n'b' \\\n  'c'\n"}
#--- {"others": {"Layout/IndentationStyle": {"Enabled": true, "EnforcedStyle": "tabs"}}, "source": "'b' \\\n'c'\n"}
