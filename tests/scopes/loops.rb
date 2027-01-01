def simple
  a = 0
  while a < 3
    b = a
    a += 1
    c = 1
    c = 2
  end
  until (d = foo)
    d = 1
    puts c
  end
  begin
    e = 1
  end while e > 10
  begin
    f = g
    g = 1
  end until f
end

def targets
  for a in a
    b = a
  end
  for c, (d, *e) in foo do end
  for *f in foo do end
  [b, c]
end

def same_code_before_the_loop
  if foo
    a = 1
    a = 2
  end
  loop_count = 0
  while foo
    a = 1
    puts a
    def other = (loop_count = 0)
  end
end

def branching_in_a_loop
  a = nil
  while foo
    puts a
    if bar
      a = 1
      a = 2
    else
      a = 3
    end
  end
end

def nested
  while foo
    a = 1
    until bar
      puts a
      a = 2
      b = 3
    end
    puts b
  end
end

def name_of_a_block_parameter
  while foo
    bar { it }
    it = 1
  end
end
