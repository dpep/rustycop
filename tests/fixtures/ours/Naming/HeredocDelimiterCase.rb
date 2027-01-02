#--- {"source": "<<-sql\n  a\n  sql\n<<~'Sql'.b(<<A)\n  SQL\nSql\nA\n<<~é\né\n<<~\"a b\"\n#{<<~b}\nb\na b\n<<`x`\nx\n<<a\n A \na\n<<ß\nß\n"}
#--- {"source": "<<~SQL\n  a\nSQL\n<<~'ΑΣ'\nΑΣ\n<<~A\na\nA\n", "config": {"EnforcedStyle": "lowercase"}}
