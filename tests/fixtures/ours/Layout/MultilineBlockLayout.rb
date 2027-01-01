#--- {"source": "é.b { |c,\n  d| e }\na do |(b, (c)), d,\n  *e, f: 1|; g\nend\na do |b; c,\n  d| (e; f)\nend\na {\n  |b,| c\n  d\n}\na do b\n  c\nend\na { _1\n}\na do it; b\nend\na { # b\n  |c| d }\n"}
#--- {"source": "  a = b { |c,\n  | (d)\n}\n->(a,\n  b) { c\n}\n-> a { b\n}\na do |b| c do |d| e\n end\nend\na do |b|\n  begin c\nend end\na { |b|; c\n}\na { |b| <<A\nA\n}\n"}
#--- {"config": {}, "source": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa do |bbbbbbbbbbbbbbbbbbbbbbbb,\n  ccccccccccccccccccccccccccccccccc| d\nend\n"}
#--- {"source": "a {\r\n  |b| c\r\n}\r\na do |b| c\r\nend\r\n"}
#--- {"why": "Only the block's own lines count, not those of what it is called on.", "source": "a.b(1,\n  2) { |c| d }\na\n  .b { c }\n  .d { e\n}\n"}
#--- {"config": {"Layout/LineLength": {"Max": 20}}, "source": "aaaaaa { |bbbbbbb,\n ccccc| d\n}\naaa { |b,\n c| d\n}\n"}
