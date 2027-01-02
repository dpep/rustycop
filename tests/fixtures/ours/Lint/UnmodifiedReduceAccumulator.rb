#--- {"source": "a.reduce { |b, c| c }"}
#--- {"source": "a.reduce { |b, c| b }"}
#--- {"source": "a.reduce { |b, c| b + c }"}
#--- {"source": "a.reduce { |b, c| c.d }"}
#--- {"source": "a.reduce { |b, c| c.d(1) }"}
#--- {"source": "a.reduce { |b, c| c.d(b) }"}
#--- {"source": "a.reduce { |b, c| c + d }"}
#--- {"source": "a.reduce { |b, c| d(c) }"}
#--- {"source": "a.reduce { |b, c| d(c, 1) }"}
#--- {"source": "a.reduce { |b, c| d(1, c) }"}
#--- {"source": "a.reduce { |b, c| d(1, e.f(c)) }"}
#--- {"source": "a.reduce { |b, c| c[1] }"}
#--- {"source": "a.reduce { |b, c| b[c] }"}
#--- {"source": "a.reduce { |b, c| b[1] }"}
#--- {"source": "a.reduce { |b, c| b[1] = c }"}
#--- {"source": "a.reduce { |b, c| b[d] }"}
#--- {"source": "a.reduce { |b, c| b[c.d] }"}
#--- {"source": "a.reduce { |b, c| b[\"#{c}\"] }"}
#--- {"source": "a.reduce { |b, c| b << c }"}
#--- {"source": "a.reduce { |b, c| c << b }"}
#--- {"source": "a.reduce { |b, c| c << d }"}
#--- {"source": "a.reduce { |b, c| \"#{c}\" }"}
#--- {"source": "a.reduce { |b, c| \"#{b}\" }"}
#--- {"source": "a.reduce { |b, c| \"#{c}d\" }"}
#--- {"source": "a.reduce { |b, c| c = 1 }"}
#--- {"source": "a.reduce { |b, c| c += 1 }"}
#--- {"source": "a.reduce { |b, c| c ||= b; c }"}
#--- {"source": "a.reduce { |b, c| b = c }"}
#--- {"source": "a.reduce { |b, c| b ||= c }"}
#--- {"source": "a.reduce { |b, c| d = c }"}
#--- {"source": "a.reduce { |b, c| d += c }"}
#--- {"source": "a.reduce { |b, c| @d = c }"}
#--- {"source": "a.reduce { |b, c| D = c }"}
#--- {"source": "a.reduce { |b, c| E::D = c }"}
#--- {"source": "a.reduce { |b, c| d, e = c }"}
#--- {"source": "a.reduce { |b, c| c, e = d }"}
#--- {"source": "a.reduce { |b, c| [c] }"}
#--- {"source": "a.reduce { |b, c| {c => 1} }"}
#--- {"source": "a.reduce { |b, c| nil }"}
#--- {"source": "a.reduce { |b, c| 1 }"}
#--- {"source": "a.reduce { |b, c| next c }"}
#--- {"source": "a.reduce { |b, c| next c, 1 }"}
#--- {"source": "a.reduce { |b, c| next b; c }"}
#--- {"source": "a.reduce { |b, c| next c if d; b }"}
#--- {"source": "a.reduce { |b, c| break c; b }"}
#--- {"source": "a.reduce { |b, c| next; c }"}
#--- {"source": "a.reduce { |b, c| e { next c }; c }"}
#--- {"source": "a.reduce { |b, c| (b; c) }"}
#--- {"source": "a.reduce { |b, c| begin; c; end }"}
#--- {"source": "a.reduce { |b, c| if d; c; else b; end }"}
#--- {"source": "a.reduce { |b, c| if d; c; else c; end }"}
#--- {"source": "a.reduce { |b, c| c if d }"}
#--- {"source": "a.reduce { |b, c| @d }"}
#--- {"source": "a.reduce { |b, c| $d }"}
#--- {"source": "a.reduce { |b, c| c; d = @e }"}
#--- {"source": "a.reduce { |b, c| c&.d }"}
#--- {"source": "a.reduce { |b, c| c&.d(1) }"}
#--- {"source": "a.reduce { |b, c| b&.[](1) }"}
#--- {"source": "a.reduce { |b, c| d(*c, 1) }"}
#--- {"source": "a.reduce { |b, c| d(c, &e) }"}
#--- {"source": "a.reduce { |b, c| c =~ /(?<f>a)/ }"}
#--- {"source": "a.reduce { |b, c| /(?<f>a)/ =~ c }"}
#--- {"source": "a.reduce { |b, c| -c }"}
#--- {"source": "a.reduce { |b, c| !c }"}
#--- {"source": "a.reduce { |b, c| c ? c : c }"}
#--- {"source": "a.reduce { |b, c| c[:a] }"}
#--- {"source": "a.reduce { |b, c| self.c }"}
#--- {"source": "a.reduce { |b, c| c.d { |f| f } }"}
#--- {"source": "a.reduce { |b, c| -> { c } }"}
#--- {"source": "a.reduce { |b, c| super(c, 1) }"}
#--- {"source": "a.reduce { |b, c| next(c) }"}
#--- {"source": "a.reduce { |b, c| next (b; c) }"}
#--- {"source": "a.reduce { |b, c| b[1, 2] }"}
#--- {"source": "a.reduce { |b, c| b[*c] }"}
#--- {"source": "a.reduce { _2 }"}
#--- {"source": "a.reduce { _1 }"}
#--- {"source": "a.reduce { _1 + _2 }"}
#--- {"source": "a.reduce { _1[1]; _2 }"}
#--- {"source": "a.reduce { _1; _2; _3 }"}
#--- {"source": "a.reduce { it }"}
#--- {"source": "reduce { |b, c| c }"}
#--- {"source": "a&.inject(1) { |b, c| c }"}
#--- {"source": "a.reduce { |(b, c), d| d }"}
#--- {"source": "a.reduce { |(b, c), d| c }"}
#--- {"source": "a.reduce { |b, (c, d)| c }"}
#--- {"source": "a.reduce { |b, *| b }"}
#--- {"source": "a.reduce { |*, b| b }"}
#--- {"source": "a.reduce { |*, b| c }"}
#--- {"source": "a.reduce { |*b| b }"}
#--- {"source": "a.reduce { |b, c = 1| c }"}
#--- {"source": "a.reduce { |b, c:| c }"}
#--- {"source": "a.reduce { |b; c| c }"}
#--- {"source": "a.reduce { |b, &c| c }"}
#--- {"source": "a.reduce { |b, c| }"}
#--- {"source": "a.reduce { |b, c| d { |c, e| next c }\n c }"}
#--- {"source": "a.reduce do |b, c|\n  next c if d\n  c\nend"}
#--- {"source": "a.each { |b, c| c }"}
#--- {"source": "a.reduce { |b, c| d.reduce { |e, f| f }\n c }"}
#--- {"source": "a.reduce(:b, &c)"}
