import { Inter, JetBrains_Mono } from 'next/font/google';

const inter = Inter({
  subsets: ['latin'],
  variable: '--font-sans',
});

const jetbrainsMono = JetBrains_Mono({
  subsets: ['latin'],
  variable: '--font-mono',
});

/** Class names every root layout puts on `<html>` so the font variables exist. */
export const fontVariables = `${inter.variable} ${jetbrainsMono.variable}`;

/** Class names every root layout puts on `<body>`. */
export const bodyClassName = 'flex min-h-screen flex-col font-sans antialiased';
