/** @type {import('tailwindcss').Config} */
export default {
  darkMode: "class",
  content: ["./index.html", "./src/**/*.{js,ts,jsx,tsx}"],
  theme: {
    extend: {
      colors: {
        // 主色调 - Cyberpunk Neon Blue
        primary: {
          50: "#E1F5FE",
          100: "#B3E5FC",
          200: "#81D4FA",
          300: "#4FC3F7",
          400: "#29B6F6",
          500: "#03A9F4",
          600: "#039BE5",
          700: "#0288D1",
          800: "#0277BD",
          900: "#01579B",
        },
        // 背景 - 深空紫黑极夜底色
        surface: {
          base: "#05050B",
          DEFAULT: "#0A0A10",
          100: "#11111A",
          200: "#181825",
          300: "#1E1E30",
          400: "#24243A",
          500: "#2F2F4A",
        },
        // 文本
        content: {
          DEFAULT: "#E8E8F0",
          secondary: "#8888A0",
          muted: "#555570",
        },
        // 功能色
        success: "#00E676",
        warning: "#FFD600",
        danger: "#FF5252",
        neutral: "#616161",
      },
      fontFamily: {
        sans: ["Outfit", "system-ui", "sans-serif"],
        mono: ["JetBrains Mono", "monospace"],
      },
      fontSize: {
        heading: ["16px", { lineHeight: "1.4", fontWeight: "700" }],
        subheading: ["13px", { lineHeight: "1.5", fontWeight: "600" }],
        body: ["12px", { lineHeight: "1.6", fontWeight: "400" }],
      },
      boxShadow: {
        glow: "0 0 20px rgba(3, 169, 244, 0.4)",
        "glow-lg": "0 0 40px rgba(3, 169, 244, 0.5)",
        "glow-success": "0 0 20px rgba(0, 230, 118, 0.4)",
        "glow-danger": "0 0 20px rgba(255, 82, 82, 0.4)",
        glass: "0 8px 32px rgba(0, 0, 0, 0.4)",
        "inner-glow": "inset 0 1px 1px rgba(255, 255, 255, 0.15), inset 0 0 20px rgba(255, 255, 255, 0.02)",
      },
      backdropBlur: {
        glass: "16px",
      },
      animation: {
        shimmer: "shimmer 2s infinite linear",
        "pulse-glow": "pulse-glow 2s infinite ease-in-out",
        "fade-in": "fade-in 0.2s ease-out",
        "slide-up": "slide-up 0.3s ease-out",
        "scale-in": "scale-in 0.2s ease-out",
      },
      keyframes: {
        shimmer: {
          "0%": { transform: "translateX(-100%)" },
          "100%": { transform: "translateX(100%)" },
        },
        "pulse-glow": {
          "0%, 100%": { opacity: "0.6" },
          "50%": { opacity: "1" },
        },
        "fade-in": {
          "0%": { opacity: "0" },
          "100%": { opacity: "1" },
        },
        "slide-up": {
          "0%": { opacity: "0", transform: "translateY(10px)" },
          "100%": { opacity: "1", transform: "translateY(0)" },
        },
        "scale-in": {
          "0%": { opacity: "0", transform: "scale(0.95)" },
          "100%": { opacity: "1", transform: "scale(1)" },
        },
      },
    },
  },
  plugins: [require("tailwindcss-animate")],
};
