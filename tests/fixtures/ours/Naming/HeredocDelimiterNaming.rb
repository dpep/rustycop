#--- {"source": "<<~END\nEND\n<<~EOS\n  a\n  EOS\n<<-'eof'\neof\n<<~'+'\n  a\n+\n<<~é\n  a\né\n<<~\"A END\"\n a\nA END\n<<~`ENDED`\na\nENDED\n<<~EOSS\nEOSS\n"}
#--- {"source": "<<~FOO\n a\nFOO\n<<~END\n a\nEND\n", "config": {"ForbiddenDelimiters": ["^FO"]}}
