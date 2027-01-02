#--- {"source": "b if a = 1"}
#--- {"source": "b if (a = 1)"}
#--- {"source": "b if a = b"}
#--- {"source": "b if a = 'b'"}
#--- {"source": "b if a = \"#{b}\""}
#--- {"source": "b if a = []"}
#--- {"source": "b if a = [1]"}
#--- {"source": "b if a = [b]"}
#--- {"source": "b if a = [[1, c]]"}
#--- {"source": "b if a = {}"}
#--- {"source": "b if a = {b: 1}"}
#--- {"source": "b if a = {b: c}"}
#--- {"source": "b if a = {b => 1}"}
#--- {"source": "b if a = {**b}"}
#--- {"source": "b if a = {b: 1, **c}"}
#--- {"source": "b if a = /b/"}
#--- {"source": "b if a = /#{b}/"}
#--- {"source": "b if a = 1..2"}
#--- {"source": "b if a = (1..b)"}
#--- {"source": "b if a = `b`"}
#--- {"source": "b if a = :b"}
#--- {"source": "b if a = nil"}
#--- {"source": "b if a = true"}
#--- {"source": "b if @a = 1"}
#--- {"source": "b if @@a = 1"}
#--- {"source": "b if $a = 1"}
#--- {"source": "b if A = 1"}
#--- {"source": "b if A::B = 1"}
#--- {"source": "b if ::A = 1"}
#--- {"source": "b if (a, b = 1, 2)"}
#--- {"source": "b if (a, b = 1)"}
#--- {"source": "b if (a, b = [c])"}
#--- {"source": "b if (a = *b)"}
#--- {"source": "b if (a = 1, *b)"}
#--- {"source": "b if (a = b, 1)"}
#--- {"source": "b if a += 1"}
#--- {"source": "b if a ||= 1"}
#--- {"source": "b if a.b = 1"}
#--- {"source": "b if a[1] = 1"}
#--- {"source": "b if c { a = 1 }"}
#--- {"source": "b if c(a = 1)"}
#--- {"source": "b if c(a = 1) { d }"}
#--- {"source": "b if c { d = 1; e }"}
#--- {"source": "b if c(a = 1) { c(a = 1) }"}
#--- {"source": "b if -> { a = 1 }"}
#--- {"source": "b if c { |d = (a = 1)| e }"}
#--- {"source": "b if def c(d = (a = 1)); a = 2; end"}
#--- {"source": "b if !(a = 1)"}
#--- {"source": "b if a = 1 and b"}
#--- {"source": "b if c && a = 1"}
#--- {"source": "b if a = d = 1"}
#--- {"source": "b if a = (1)"}
#--- {"source": "b if a = -1"}
#--- {"source": "b if a = %w[b]"}
#--- {"source": "b if a = __FILE__"}
#--- {"source": "b if a = 1r"}
#--- {"source": "b if c = begin; a = 1; end"}
#--- {"source": "b if c { a = 1; }.d(a = 1)"}
#--- {"source": "while a = 1\nend"}
#--- {"source": "until a = 1\nend"}
#--- {"source": "a while b = 1"}
#--- {"source": "begin; end while a = 1"}
#--- {"source": "begin; end until a = 1"}
#--- {"source": "a = 1 ? b : c"}
#--- {"source": "b unless a = 1"}
#--- {"source": "if a\nelsif b = 1\nend"}
#--- {"source": "case a = 1\nwhen b\nend"}
#--- {"source": "if a; b = 1; end"}
#--- {"source": "if (if b = 1 then c end); end"}
#--- {"source": "b if (a =\n  1)"}
#--- {"source": "b if a = <<~A\n  A\nA"}
