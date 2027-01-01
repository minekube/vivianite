FROM gcr.io/distroless/cc-debian12:nonroot
COPY --chmod=755 vivianite /vivianite
ENTRYPOINT ["/vivianite"]
