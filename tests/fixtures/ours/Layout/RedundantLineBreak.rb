#--- {"why": "RuboCop compares the scope without as many of its last characters as the file has carriage returns.", "source": "def a\r\n  raise b,\r\n    'c'\r\nend\r\nraise b,\r\n  'c'\r\n"}
#--- {"why": "A carriage return left of `\\r\\r\\n` is not in the line, and counts for what comes after.", "others": {"Layout/LineLength": {"Enabled": true, "Max": 12}}, "source": "foo(a,\r\r\n    bbb)\r\r\nfoo(a,\r\r\n   bbbb)\r\r\n"}
#--- {"why": "The text of a heredoc can be amid a call that comes after it."}
<<~EOS ? a : b
EOS
  .bar
#--- {"why": "Joined to the word before it, a word that starts with a dot is no word."}
foo(%w[a
  .b])
