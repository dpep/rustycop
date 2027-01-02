#--- {"source": "group :a do\nend\ngroup :a\ngroup 'a' do end\ngroup :b, :a\ngroup :a, :b do\nend\ngroup a: 1, b: 2\ngroup b: 2, a: 1\nsource 'c' do\n  group :a\n  group(:a)\nend\nsource 'd' do\n  group :a\nend\ngroup\ngroup\n"}
#--- {"source": "group A\ngroup A\ngroup :a, optional: true\ngroup({optional: true}, :a)\npath { group :é }\npath { group :é }\n"}
