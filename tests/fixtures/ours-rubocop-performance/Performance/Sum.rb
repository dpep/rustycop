#---
a.inject(:+)
a.reduce(:+)
a.inject(&:+)
a.inject(0, :+)
a.inject(0, &:+)
a.inject(1, :+)
a.inject(0.0, :+)
a.inject('', :+)
a.inject(b, :-)
[1, 2].inject(:+)
[].inject(:+)
[].inject(1, :+)
a&.inject(:+)
inject(:+)
a.inject { |b, c| b + c }
a.inject { |b, c| c + b }
a.inject(0) { |b, c| b + c }
a.inject(1) { |b, c| b + c }
a.inject { |b, c| b + c.d }
a.inject { |b, c| b + b }
a.inject { _1 + _2 }
a.inject { |b, c, d| b + c }
a.inject(1, 2) { |b, c| b + c }
[].inject { |b, c| b + c }
a.map { |b| b }.sum
a.map(&:b).sum
a.collect(&:b).sum(1)
a.map(&:b).sum(0)
a.map { |b| b }.sum(1.0)
a.map { |b| b }.sum { |c| c }
a.map { |b| b }.sum(&:c)
a.map { _1 }.sum
a&.map(&:b)&.sum
map(&:b).sum
a.map.sum
a.map(1) { |b| b }.sum
a.map(&:b).sum(1, 2)
a.map { |b| b }.sum { _1 }
a
  .map { |b| b }
  .sum
a.map do |b|
  b
end.sum
#--- {"config": {"OnlySumOrWithInitialValue": true}}
a.inject(:+)
a.inject(0, :+)
a.inject { |b, c| b + c }
a.map(&:b).sum
#--- {"config": {"SafeAutoCorrect": true}}
a.inject(:+)
a.inject(0, :+)
a.inject { |b, c| b + c }
