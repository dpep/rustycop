#--- {"why": "Without a token before it, `__END__` ends nothing.", "source": "\n__END__\n\tx = 0\n\tx = 0"}
#--- {"why": "Without a token before it, `__END__` ends nothing.", "config": {"EnforcedStyle": "tabs"}, "source": "__END__\n\n\n  x = 0"}
#--- {"why": "A carriage return left of `\\r\\r\\n` is not in the line, and counts for what comes after.", "source": "x = 1\r\r\n\ty = 2\r\r\n\tz = 3\n"}
