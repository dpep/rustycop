#--- {"source":"é = 1 \nb = 'é'\t \n\u00a0\nc\u3000 \nd\u2028\ne\f\n  \n \t\n"}
#--- {"source":"é = <<~A \n    é  \n      \n  \n   \n    b\n  #{<<~B} \n    é \n    \n  B\n  c\t\nA\n"}
#--- {"source":"é = <<~'A'\n    é  \n      \n  \n    b\nA\n"}
#--- {"source":"é = <<~A\n    é\n \u00a0    \n      \u00a0\nA\n"}
#--- {"source":"é = <<A \n é \nA\nb = 1 \n", "config":{"AllowInHeredoc":true}}
#--- {"source":"<<~A\n  é \nA\n"}
#--- {"source":"é = 1 \n__END__\nb \n"}
#--- {"source":"é = 'a \n b' \n=begin \n é \n=end \n"}
#--- {"source":"é = 1 "}
