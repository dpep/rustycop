#--- {"source": "if a == 1\n  b\nelsif a == 2 || a == 3\n  c\nelsif (4 == a)\n  d\nelse\n  e\nend\n"}
#--- {"source": "  if a.is_a?(B)\n    b\n  elsif a.is_a?(C) || a === D\n    c\n  elsif E === a || (1..2).include?(a) || (1..3).cover?(a)\n    d\n  end\n"}
#--- {"source": "if /a/ =~ a\nelsif a =~ /b/\nelsif a.match?(/c/) || /d/.match?(a) || a.match(/e/)\nend\n"}
#--- {"source": "if a.eql?(B)\nelsif a.equal?(CC)\nelsif a == :d\nend\nif a == B\nelsif a == 1\nelsif a == 2\nend\nif a == 1\nelsif a == Foo\nelsif a == 2\nend\n"}
#--- {"source": "if a == 1\nelsif b == 2\nelsif a == 3\nend\nif a == 1\nelsif a > 2\nelsif a == 3\nend\nif a == 1\nelsif a == 2\nend\nif a\nelsif a == 1\nelsif a == 2\nend\nif a && b\nelsif a == 1\nelsif a == 2\nend\n"}
#--- {"source": "if a == 1\nelsif a =~ /(?<x>b)/\nelsif a == 2\nend\nif a == 1\nelsif /(?<x>b)/ =~ a\nelsif a == 2\nend\nif a == 1\nelsif a.match(/(?<x>b)/)\nelsif a == 2\nend\nif a == 1\nelsif a.match?(/(?<x>b)/)\nelsif a == 2\nend\n"}
#--- {"source": "if (1..2).include?(a)\nelsif [1, 2].include?(a)\nelsif a == 3\nend\nif a == 1\nelsif ((1..2)).cover?(a)\nelsif b.cover?(a)\nend\n"}
#--- {"source": "if a == 1\nelsif a == 2\nend\n", "config": {"MinBranchesCount": 2}}
