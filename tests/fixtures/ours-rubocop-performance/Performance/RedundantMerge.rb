#---
a.merge!(b: 1)
a.merge!(b: 1, c: 2)
a.merge!(b: 1, c: 2, d: 3)
a.merge!('b' => 1, c => 2)
a.merge!("b": 1, "c d": 2)
a.merge!(b:)
a.merge!(:b => 1)
a.merge!({ b: 1 })
a.merge!({})
a.merge!(**b)
a.merge!(b: 1, **c)
a.merge!(b)
merge!(b: 1)
a&.merge!(b: 1)
c = a.merge!(b: 1)
a.b.merge!(c: 1, d: 2)
a.b.merge!(c: 1)
a.b.merge!(c: 1, d: 2) if e
@a.merge!(c: 1, d: 2) if e
#---
a = {}
a.merge!(b: 1, c: 2)
a.merge!(b: 1, c: 2) if d
a.merge!(b: 1, c: 2) unless d
a.merge!(b: 1, c: 2) while d || e
  a.merge!(b: 1,
           c: [
             2
           ]) until d
if e
	a.merge!(b: 1, c: 2)
end
if e then a.merge!(b: 1, c: 2) end
e ? a.merge!(b: 1, c: 2) : nil
a.merge!(b: 1, c: { d: 2,
  e: 3 })
e && a.merge!(b: 1, c: 2)
#---
a.each_with_object({}) { |b, c| c.merge!(b => 1) }
a.each_with_object({}) { |b, c| d; c.merge!(b => 1) }
a.each_with_object({}) { |b, c| c.merge!(b => 1); d }
a.each_with_object({}) { |b, c| c.d.merge!(b => 1) }
a.each_with_object({}) { |b, c| b.merge!(b => 1) }
a.each_with_object({}) { |b, c| c.merge!(b => 1, 2 => 3) }
a.each_with_object({}) { |(b, d), c| c.merge!(b => d) }
a.each_with_object({}) { |c| c.merge!(b => d) }
a.each_with_object { |b, c| c.merge!(b => d) }
a.inject({}) { |b, c| c.merge!(b => d) }
a&.each_with_object({}) { |b, c| c.merge!(b => d) }
a.each_with_object({}) { |b, c| c.merge!(b => d) if e }
a.each_with_object({}) { |b, c| e if c.merge!(b => d) }
#--- {"config": {"MaxKeyValuePairs": 1}, "others": {"Layout/IndentationWidth": {"Width": 4}}}
@a.merge!(b: 1, c: 2)
@a.merge!(b: 1)
#--- {"config": {"MaxKeyValuePairs": 3}, "others": {"Layout/IndentationWidth": {"Width": 4}}}
@a.merge!(b: 1, c: 2, d: 3) if e
