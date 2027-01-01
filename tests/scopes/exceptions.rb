def rescued
  a = 1
  a = foo
  b = 1
rescue Foo, c = Bar => d
  puts a
  e = 1
rescue => e
  b = 2
else
  b = 3
ensure
  puts b
  f = 1
end

def retried
  a = 0
  begin
    a += 1
    b = a
    c = 1
  rescue
    puts c
    c = 2
    retry if a < 3
  end
end

def cut_short
  begin
    if foo
      a = 1
      a = bar
    end
    b = 1
    b = 2 if foo
  rescue Foo
    puts a
  end
  puts b
  begin
    c = 1 if foo
    c = 2
  ensure
    puts c
  end
  c
end

def modifier
  a = foo rescue a = 1
  a
end

begin
  a = 1
ensure
  a = 2
end
