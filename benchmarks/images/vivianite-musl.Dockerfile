# The static program, as Gate downloads it, and nothing else
FROM scratch
COPY --chmod=755 vivianite /vivianite
USER 65532
ENTRYPOINT ["/vivianite"]
