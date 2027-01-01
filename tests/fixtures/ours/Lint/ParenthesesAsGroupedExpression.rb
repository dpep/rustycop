#---
def x
  a (yield 1)
  a (yield)
end
a (1)
a (1).b
a (1) + 1
a (1), 2
a (1) if b
a (1) while b
a (1) until b
a (b if c)
a (b while c)
a ((1))
a (1..2)
a (1)..2
a (b c)
a (b.c 1)
a (b = c 1)
a (b = c)
a (b d: 1)
a (b) ? 1 : 2
a (b) && c
a (b) { c }
a (b) do
end
a (b; c)
a ()
a.b (1)
a&.b (1)
a.b (1).c
a.b (1) { 2 }
a = b (1)
a (1)[0]
a (super 1)
a (not b)
a (-1)
a -(1)
a (1) => b
a (1) rescue 2
a (1) unless b
a (b += c 1)
a (B = c 1)
a (@b = c 1)
a (b, c = d 1)
a (b = (c 1))
a (!b 1)
a (b.c = d 1)
a (b[0] = d 1)
a (b ||= d 1)
a (begin; 1; end)
a (case b when 1 then 2 end)
a (if b then c end)
puts (a b do end)
a (defined? b)
a (while b do c end)
a (b until c)
a (b unless c)
a (@b = c)
a (b(c d))
a ((b c) + 1)
a (b(1) { c d })
a (b.c = (d e))
#--- {"ruby":"2.7","why":"this is a `match_pattern` before Ruby 3.0"}
a.do_something (a in a)
