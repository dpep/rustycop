#--- {"source": "a do b end"}
#--- {"source": "a do |b| c end"}
#--- {"source": "a do |b, (c, d)| end"}
#--- {"source": "-> do a end"}
#--- {"source": "->(a) do b end"}
#--- {"source": "-> a do b end"}
#--- {"source": "a do end # b"}
#--- {"source": "a do _1 end"}
#--- {"source": "a do it end"}
#--- {"source": "a(<<~A) do b end\n  c\nA"}
#--- {"source": "a(<<~A) do |b| c end\n  c\nA"}
#--- {"source": "a(<<~A, <<~B) do c(<<~D) end\n  1\nA\n  2\nB\n  3\nD"}
#--- {"source": "a(<<~A) do b end.c\n  1\nA"}
#--- {"source": "a(<<~A) do b end # c\n  1\nA"}
#--- {"source": "a do b(<<~A) end\n  1\nA"}
#--- {"source": "a do b(<<~A, <<~B) end\n  1\nA\n  2\nB"}
#--- {"source": "a do b(<<~A) end.c\n  1\nA"}
#--- {"source": "a { b do c end }"}
#--- {"source": "a do b do c end end"}
#--- {"source": "a(b do c end) do d end"}
#--- {"source": "a\n  .b do c end"}
#--- {"source": "a do <<~A; end\nA"}
#--- {"source": "(a <<~A; b do c end)\nA"}
#--- {"source": "a do |b; c| d end"}
#--- {"source": "a do |b,| d end"}
#--- {"source": "a do || d end"}
#--- {"source": "a(<<~A) do end\nA"}
#--- {"source": "a do b end", "others": {"Layout/RedundantLineBreak": {"Enabled": true, "InspectBlocks": true}, "Layout/LineLength": {"Enabled": true, "Max": 20}}}
#--- {"source": "a(1) do |b| c; d end", "others": {"Layout/RedundantLineBreak": {"Enabled": true, "InspectBlocks": true}, "Layout/LineLength": {"Enabled": true, "Max": 20}}}
#--- {"source": "a do\n  b end", "others": {"Layout/RedundantLineBreak": {"Enabled": true, "InspectBlocks": true}, "Layout/LineLength": {"Enabled": true, "Max": 20}}}
