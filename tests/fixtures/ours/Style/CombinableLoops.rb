#--- {"source": "a.each { |b| c }\na.each { |b| d }\na.each { |b| e }\n"}
#--- {"source": "a.each do |b|\n  c\nend\na.each { |b| d }\n\na.each do |b| # é\n  e\nend\n"}
#--- {"source": "a.each { |b| c }; a.each { |b| d }\na.b_each(1) { c }\na.b_each(1) { d }\na.b_each(2) { d }\n"}
#--- {"source": "a.each { _1 }\na.each { _1 + 1 }\na.each { _1 + _2 }\na.each { it }\na.each { it }\na.each { |it| it }\n"}
#--- {"source": "a.each { |b| c }\na.each { |c| c }\na.each { }\na.each { |c| c }\n"}
#--- {"source": "each { |b| c }\neach { |b| c }\na&.each { |b| c }\na&.each { |b| c }\na.each { |b| c }\n"}
#--- {"source": "a.each do |b|\n  c\nrescue\n  d\nend\na.each do |b|\n  c\nend\n"}
#--- {"source": "a.each do |b|\n  c\nend\na.each do |b| # rubocop:disable A/B\n  c\nend\na.each do |b| #rubocop : disable A/B\n  c\nend\n"}
#--- {"source": "a.each do |b|\n  c\nend\na.each do |b|\n  c\nend\na.each do |b| # rubocop:disable Style/CombinableLoops\n  c\nend\n"}
#--- {"source": "a.each do |b|\n  c\nend\na.each do |b| # rubocop:disable Style/CombinableLoops\n  c\nend\na.each { |b|\n  c\n}\n"}
#--- {"source": "for a in b do c end\nfor a in b do d end\nfor a in b\n  e\nend\nfor é in b\n  e\nend\nfor a in b; end\nfor a in b do c end\n"}
#--- {"source": "begin\n  a.each { |b| c }\n  a.each { |b| d }\nend\n(a.each { |b| c }; a.each { |b| d })\nx do\n  a.each { |b| c }\n  a.each { |b| d }\nend\n"}
#--- {"source": "a.each do c end\na.each do d end\na.each() { d }\na.each {\n  d }\n"}
