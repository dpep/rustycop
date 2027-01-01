def conditions(a)
  if a
    b = 1
  elsif foo
    b = 2
    b = 3
  else
    b = 4 unless c = 5
  end
  puts b
  d = 1 if foo
  d = 2
  d ? e = 1 : e = 2
  e
  (f = 1) && (g = 2) || (h = 3)
  [f, g]
end

def cases(a)
  case a
  when b = 1, c = 2
    d = 1
  when 3 then d = 2
  else
    d = 3
  end
  d
  case
  when e = 1 then e = 2
  end
  case a
  in Integer => f if f > 1
    g = f
  in {h:, i: [j, *k]}
    g = [h, j]
  in [*, l, *]
    nil
  else
    g = 3
  end
  g
  a => m
  a in n
end

def modifiers
  a = 1
  puts a if a = 2
  b = 1
  puts(<<~TEXT) if b = 2
    #{b}
  TEXT
  c = 1
  c = 2 while c = 3
  c
  (d = 1) if (e = foo) && e
  d
end
