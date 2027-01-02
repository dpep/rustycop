#---
case a
when *b
  1
when c
  2
end
case a
when *b then 1
when *c, d then 2 # e
when f, *g, h
  # i
  3
  4
else
  5
end
case a
when *b
  # c
when d
end
case a
when b, *c
  1
end
case a
when *b, c, *d
  1
end
case
when *b, c, *d, e then 1
when *f
end
case a
when *[1, 2], 3
  1
when *b
end
case a
when *%w[b c], *d, 1
  1
end
  case a when *b then 1
  when c then 2 end
#---
case a
when *b, *c
  # 1
  d # 2
  # 3
when *e, 1 then
  # 4
  f
when 2
  g
  # 5
end
#---
a = case b
    when *c
      é = 1
      é
    when *d, 'é', *e then
      case f
      when *g, 1, *h
        i
      when 2
        j
      end
    when 3
    end
#---
case
when *a, b
  1
when *a, b
  1
end
