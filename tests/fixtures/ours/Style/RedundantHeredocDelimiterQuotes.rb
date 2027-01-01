#--- {"source": "a(<<~'A', <<-\"B\", <<'C')\n  é\nA\n  #{b}\n  B\n#d\nC\n<<'A B'\nA B\n<<\"É\"\nÉ\n<<~'A'\n  #\nA\n<<'A'\n\\A\nA\n<<\"A\"\n\\#{a} #@b \\\\\nA\n"}
#--- {"source": "<<~'A'.b\r\n  b\r\n  A\r\n<<~`A`\r\nA\r\n<<~C\r\n  #{<<~\"D\"}\r\n    d\r\n  D\r\nC\r\n"}
#--- {"source": "<<~'A'\n  #a { # $ @b\nA\n<<~'A'\n  #$a\nA\n<<~'end'\nend\n<<-'a1_'\na1_\n<<~''\nb\n\n"}
