#---
a.map { |b| b }.flatten
a.map(&:b).compact
a.first(1).uniq
a.first.uniq
a.first('b').uniq
a.first(b).uniq
a.first(B).uniq
a.zip(b).map { |c| c }
a.zip { 1 }.map { |c| c }
a.select { |b| b }.select { |c| c }
a.select(&:b).select { |c| c }
a.select(1) { |b| b }.select { |c| c }
a.select { _1 }.reject { it }
a.lazy.map { |b| b }.compact
(a + b).uniq
a.+(b).uniq
a&.map { |b| b }.flatten
a.map { |b| b }&.flatten
a.flatten.first
compact.flatten(1)
compact.uniq { |a| a }
a.shift(1).sort_by { |b| b }.sort
a.product(b).sort { |c, d| d <=> c }
