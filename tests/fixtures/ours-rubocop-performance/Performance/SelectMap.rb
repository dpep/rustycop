#---
a.select(&:b).map(&:c)
a.filter(&:b).map { |c| c }
a.select { |b| b }.map(&:c)
a.select { |b| b }.map { |c| c }
a.select { |b| b }.map { _1 }
a.select { _1 }.map { |c| c }
a.select(:b).map(&:c)
a.select(&b).collect(&:c)
a.select.map
a&.select(&:b)&.map(&:c)
select(&:b).map(&:c)
b.map(a.select(&:c))
b.map(a.select { |c| c }) { |d| d }
a.select { |b| b }.c.map(&:d)
a.select { |b| b }
  .map do |c|
    c
  end
map { select { |b| b } }
