#---
x.each_with_object({}) { |a, h| h[a.b] = a }
x&.each_with_object({}) { |a, h| h[a.b] = a }
each_with_object({}) do |a, h| h[a.b] = a end
x.each_with_object({}) { |a, h| h[a] = a }
x.each_with_object({}) { |a, h| h[a.b, 1] = a }
x.each_with_object({}) { |a, h| h[h] = a }
x.each_with_object({}) { |a, h| h[b { |h| 1 }] = a }
x.each_with_object({}) { |a, h| h[a.h] = a }
x.each_with_object({}) { |a, h| h&.[]=(a.b, a) }
x.each_with_object({}) { |a, h| h.[]=(a.b, a) }
x.each_with_object({}) { |a, h| h.store(a.b, a) }
x.each_with_object({}) { |a, h| h[a.b] = a; c }
x.each_with_object({}) { |a, h| h[a.b] ||= a }
x.each_with_object({}) { |(a, b), h| h[a.b] = a }
x.each_with_object({}) { |a, *h| h[a.b] = a }
x.each_with_object({}) { |a = 1, h| h[a.b] = a }
x.each_with_object({}) { |a, h; c| h[a.b] = a }
x.each_with_object({ a: 1 }) { |a, h| h[a.b] = a }
x.each_with_object([]) { |a, h| h[a.b] = a }
x.each_with_object({}, 1) { |a, h| h[a.b] = a }
x.each_with_object({}) { _2[_1.b] = _1 }
x.each_with_object({}) { |a, h| h[{ a => 1 }] = a }
x.each_with_object({}) { |a, h| h[c, *d] = a }
x.each_with_object({}) { |a, h| h[*d] = a }
#---
x.to_h { |a| [a.b, a] }
x&.to_h do |a| [a.b, a] end
to_h { |a| [a.b, a] }
x.to_h { [_1.b, _1] }
x.to_h { [_1.b, _2] }
x.to_h { [_1, _1] }
x.to_h { |a| [a, a] }
x.to_h { |a| [1, a] }
x.to_h { |a| [b, c] }
x.to_h { |a, b| [a.b, a] }
x.to_h { |a,| [a.b, a] }
x.to_h { |*a| [a.b, a] }
x.to_h { |(a)| [a.b, a] }
x.to_h { |a; b| [a.b, a] }
x.to_h { |a| [a.b, a, 1] }
x.to_h { |a| [*b, a] }
x.to_h { |a| b; [a.b, a] }
x.to_h { |a| [[1, 2], a] }
x.to_h { |a| [{ b: 1 }, a] }
x.to_h { |a|
  # b
  [
    a.b, # c
    a,
  ]
}
x.to_h(1) { |a| [a.b, a] }
x.to_h() { |a| [a.b, a] }
x.to_h { [] }
x.to_h { }
x.to_h(&a)
#---
x.map { |a| [a.b, a] }.to_h
x.collect { |a| [a.b, a] }.to_h
x&.map { |a| [a.b, a] }&.to_h
map { |a| [a.b, a] }.to_h
x.map { [_1.b, _1] }.to_h
x.flat_map { |a| [a.b, a] }.to_h
x.map(1) { |a| [a.b, a] }.to_h
x.map { |a| [a.b, a] }.to_h(1)
x.map { |a| [a.b, a] }.to_h { |b| b }
x.map { |a| [a.b, a] }.to_h { |b| [b.c, b] }
x.map { |a| [a.b, a] }
  .to_h
x.map { |a| [a.b, a] } # c
  .to_h
x.map do |a|
  [a.b, a]
end.to_h.b
x.map { |a| [a, a] }.to_h
Hash[x.map { |a| [a.b, a] }]
::Hash[x.map { |a| [a.b, a] }]
Hash [x.map { |a| [a.b, a] }]
Hash[ x.map { |a| [a.b, a] } ]
Hash[x.map { [_1.b, _1] }]
Hash[x.map { |a| [a.b, a] }, 1]
Hash[*x.map { |a| [a.b, a] }]
Hash&.[](x.map { |a| [a.b, a] })
Hash.[](x.map { |a| [a.b, a] })
A::Hash[x.map { |a| [a.b, a] }]
Hash[x&.map() { |a| [a.b, a] }]
Hash[x.map { |a| [a.b, a] }.to_h]
#---
x.map { |a| [a.c.map { |d| [d.e, d] }.to_h, a] }.to_h
x.to_h { |a| [a.c.to_h { |d| [d.e, d] }, a] }
x.to_h { |a| [b.to_h { |d| [d.e, d] }, a] }.to_h { |a| [a.b, a] }
Hash[x.map { |a| [Hash[a.map { |d| [d.e, d] }], a] }]
x.each_with_object({}) { |a, h| h[a.to_h { |d| [d.e, d] }] = a }
#--- {"ruby": "3.4"}
x.to_h { [it.b, it] }
x.to_h { [it, it] }
x.map { [it.b, it] }.to_h
Hash[x.map { [it.b, it] }]
#--- {"ruby": "2.5"}
x.to_h { |a| [a.b, a] }
x.map { |a| [a.b, a] }.to_h
