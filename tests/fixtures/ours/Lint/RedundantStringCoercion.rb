#--- {"source": "\"#{a.to_s} #{b; c&.to_s} #{to_s} #{d.to_s(1)} #{}\"\n`#{a.to_s}`\n/#{é.to_s}/\n:\"#{a.to_s { }}\"\nputs a.to_s, b.to_s, to_s\nwarn(a.to_s, c: d.to_s)\nputs(*a.to_s)\na.puts b.to_s\nprint a.to_s()\n%W[#{a.to_s}]\n\"#{a.to_s.to_s}\"\n"}
#--- {"source": "\"#{a <<~B.to_s}\"\n  c\nB\nputs <<~A.to_s\n  b\nA\nputs <<~A\n  #{b.to_s}\nA\nputs a(<<~A).to_s\n  b\nA\nputs \"a\n\".to_s\nputs a\n  .to_s # b\n"}
#--- {"source": "puts <<~A .to_s\nA\nputs a(<<~A) .to_s\n  b\nA\n"}
